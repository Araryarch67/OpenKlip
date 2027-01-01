//! Jadwal mingguan automation: hari dan jam jalannya, batas klip per hari, dan perintah untuk menyusunnya sekaligus.

use crate::config::{Automation, MediaPolicy, Settings};
use anyhow::{Context, Result, bail, ensure};
use chrono::{Datelike, Duration, NaiveDateTime, NaiveTime};
use serde_json::{Value, json};

pub const DAYS: [&str; 7] = ["senin", "selasa", "rabu", "kamis", "jumat", "sabtu", "minggu"];
const ENGLISH: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

fn clock(t: &str) -> Result<NaiveTime> {
    NaiveTime::parse_from_str(t.trim(), "%H:%M").ok().with_context(|| format!("jam {t} tidak dikenal, tulis seperti 18:30"))
}

impl Automation {
    pub fn check(&self) -> Result<()> {
        ensure!(self.days.iter().all(|d| (1..=7).contains(d)), "hari automation harus 1 (Senin) sampai 7 (Minggu)");
        ensure!(self.per_day <= 50, "batas klip per hari paling banyak 50");
        for t in [&self.from, &self.until] {
            if !t.is_empty() {
                clock(t)?;
            }
        }
        Ok(())
    }

    /// Rentang jalan yang dimulai `back` hari sebelum `now`. Jam selesai yang lebih awal berarti lewat tengah malam.
    fn span(&self, now: NaiveDateTime, back: i64) -> Option<(NaiveDateTime, NaiveDateTime)> {
        let day = now.date() - Duration::days(back);
        if !self.days.is_empty() && !self.days.contains(&(day.weekday().number_from_monday() as u8)) {
            return None;
        }
        let at = |t: &str| clock(t).unwrap_or(NaiveTime::MIN);
        let start = day.and_time(at(&self.from));
        let mut end = day.and_time(at(&self.until));
        if end <= start {
            end += Duration::days(1);
        }
        // Tanpa jam selesai: sampai akhir hari itu.
        if self.until.is_empty() {
            end = (day + Duration::days(1)).and_time(NaiveTime::MIN);
        }
        Some((start, end))
    }

    /// Mulainya jadwal yang sedang berlaku; `None` bila sekarang bukan waktunya.
    pub fn open_since(&self, now: NaiveDateTime) -> Option<NaiveDateTime> {
        (0..=1).filter_map(|b| self.span(now, b)).find(|(s, e)| *s <= now && now < *e).map(|x| x.0)
    }

    /// Mulainya jadwal berikutnya setelah `now`.
    pub fn next_open(&self, now: NaiveDateTime) -> Option<NaiveDateTime> {
        (0..=7).filter_map(|d| self.span(now, -d)).map(|x| x.0).find(|s| *s > now)
    }
}

fn day(v: &str) -> Option<Vec<u8>> {
    let v = v.trim().to_lowercase().replace('\'', "");
    Some(match v.as_str() {
        "setiap hari" | "tiap hari" | "semua" | "every day" | "daily" => vec![],
        "hari kerja" | "weekdays" => (1..=5).collect(),
        "akhir pekan" | "weekend" => vec![6, 7],
        "ahad" => vec![7],
        _ => {
            let i = v.parse::<usize>().ok().filter(|n| (1..=7).contains(n)).map(|n| n - 1)
                .or_else(|| (v.len() >= 3).then(|| DAYS.iter().position(|d| d.starts_with(&v)).or_else(|| ENGLISH.iter().position(|d| d.starts_with(&v))))?)?;
            vec![i as u8 + 1]
        }
    })
}

fn days(v: &Value) -> Result<Vec<u8>> {
    let l: Vec<String> = match v {
        Value::Array(l) => l.iter().map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_string)).collect(),
        Value::String(s) => s.split(',').map(str::to_string).collect(),
        _ => bail!("days berisi daftar hari, misalnya [\"senin\", \"kamis\"]"),
    };
    let mut out = vec![];
    for x in l.iter().filter(|x| !x.trim().is_empty()) {
        let d = day(x).with_context(|| format!("hari {x} tidak dikenal"))?;
        if d.is_empty() {
            return Ok(vec![]);
        }
        out.extend(d);
    }
    out.sort();
    out.dedup();
    Ok(if out.len() == 7 { vec![] } else { out })
}

/// Cari satu benda dari ID, nama lengkap, atau potongan nama yang hanya cocok ke satu benda.
fn pick(list: &[(String, String)], want: &str, what: &str) -> Result<String> {
    let w = want.trim().to_lowercase();
    if let Some(x) = list.iter().find(|x| x.0 == want.trim()).or_else(|| list.iter().find(|x| x.1.to_lowercase() == w)) {
        return Ok(x.0.clone());
    }
    let l: Vec<_> = list.iter().filter(|x| !w.is_empty() && x.1.to_lowercase().contains(&w)).collect();
    match l.as_slice() {
        [x] => Ok(x.0.clone()),
        [] => bail!("{what} {want} tidak ada. Yang ada: {}", list.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(", ")),
        l => bail!("{what} {want} cocok ke beberapa: {}. Tulis nama lengkapnya", l.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(", ")),
    }
}

fn picks(v: &Value, list: &[(String, String)], what: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = vec![];
    let l = match v {
        Value::String(_) => std::slice::from_ref(v),
        _ => v.as_array().with_context(|| format!("daftar {what} tidak valid"))?,
    };
    for x in l {
        let id = pick(list, x.as_str().unwrap_or(""), what)?;
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

fn names(ids: &[String], list: &[(String, String)]) -> Vec<String> {
    ids.iter().map(|i| list.iter().find(|x| x.0 == *i).map_or(i.clone(), |x| x.1.clone())).collect()
}

fn channels(s: &Settings) -> Vec<(String, String)> {
    s.channels.iter().map(|c| (c.id.clone(), c.name.clone())).collect()
}

/// Susun daftar automation baru dari permintaan. Belum menyimpan apa pun.
pub fn plan(s: &Settings, accounts: &[(String, String)], a: &Value) -> Result<Vec<Automation>> {
    let ch = channels(s);
    let one = [a.clone()];
    let items = if a.get("automations").is_some() { a["automations"].as_array().context("automations harus berupa daftar")?.as_slice() } else { &one };
    ensure!(!items.is_empty(), "isi dulu automation-nya");
    let mut all = s.automations.clone();
    let mut used: Vec<String> = vec![];
    for x in items {
        let list = if x["channels"].is_null() { None } else { Some(picks(&x["channels"], &ch, "channel")?) };
        let on = if x["days"].is_null() { None } else { Some(days(&x["days"])?) };
        let named = x["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
        let at = match x["id"].as_str().filter(|i| !i.is_empty()) {
            Some(id) => Some(all.iter().position(|m| m.id == id).with_context(|| format!("automation {id} tidak ada"))?),
            // Permintaan yang sama boleh diulang tanpa menjadi ganda.
            None => all.iter().position(|m| !used.contains(&m.id) && match &named {
                Some(n) => m.name.to_lowercase() == n.to_lowercase(),
                None => list.as_ref() == Some(&m.channels) && on.clone().unwrap_or_default() == m.days,
            }),
        };
        let at = match at {
            Some(i) => i,
            None => {
                ensure!(list.as_ref().is_some_and(|l| !l.is_empty()), "automation baru butuh channels");
                let id = uuid::Uuid::new_v4().simple().to_string();
                // Tanpa pilihan, klipnya masuk ke akun yang sudah dipakai untuk klip otomatis.
                let accounts = s.accounts.values().flatten().cloned().collect();
                all.push(Automation { id: format!("a{}", &id[..10]), name: names(list.as_deref().unwrap_or_default(), &ch).join(", "), accounts, enabled: true, ..Default::default() });
                all.len() - 1
            }
        };
        let m = &mut all[at];
        if let Some(n) = named {
            m.name = n;
        }
        if let Some(l) = list {
            m.channels = l;
        }
        if let Some(d) = on {
            m.days = d;
        }
        for (k, to) in [("from", &mut m.from), ("until", &mut m.until)] {
            if let Some(t) = x[k].as_str() {
                *to = if t.trim().is_empty() { String::new() } else if t.trim() == "24:00" { "00:00".into() } else { clock(t)?.format("%H:%M").to_string() };
            }
        }
        if !x["per_day"].is_null() {
            m.per_day = x["per_day"].as_u64().filter(|n| *n <= 50).context("per_day harus 0 sampai 50")? as u32;
        }
        if !x["accounts"].is_null() {
            m.accounts = picks(&x["accounts"], accounts, "akun")?;
        }
        if let Some(e) = x["enabled"].as_bool() {
            m.enabled = e;
        }
        m.check()?;
        used.push(m.id.clone());
    }
    if a["replace"] == true {
        all.retain(|m| used.contains(&m.id));
    }
    Ok(all)
}

/// Keadaan jadwal untuk agent: tiap automation, isi tiap hari, dan apa yang masih menghalangi.
pub fn view(s: &Settings, accounts: &[(String, String)], now: NaiveDateTime, paused: bool, window: bool) -> Value {
    let ch = channels(s);
    let list: Vec<Value> = s.automations.iter().map(|m| {
        let day_names: Vec<&str> = if m.days.is_empty() { DAYS.to_vec() } else { m.days.iter().filter_map(|d| DAYS.get((*d as usize).wrapping_sub(1)).copied()).collect() };
        json!({"id":m.id,"name":m.name,"channels":names(&m.channels, &ch),"days":day_names,"from":m.from,"until":m.until,"per_day":m.per_day,"accounts":names(&m.accounts, accounts),"enabled":m.enabled,
            "sedang_waktunya":m.enabled && m.open_since(now).is_some(),"mulai_berikutnya":m.next_open(now).filter(|_| m.enabled).map(|t| t.format("%Y-%m-%d %H:%M").to_string())})
    }).collect();
    let on = |d: u8| s.automations.iter().filter(|m| m.enabled && (m.days.is_empty() || m.days.contains(&d))).map(|m| m.name.as_str()).collect::<Vec<_>>();
    let week: serde_json::Map<String, Value> = DAYS.iter().enumerate().map(|(i, n)| (n.to_string(), json!(on(i as u8 + 1)))).collect();
    let mut note: Vec<String> = vec![];
    if !s.schedule_enabled {
        note.push("Pengulangan otomatis mati. Nyalakan dengan settings.save {\"schedule_enabled\": true}".into());
    } else if paused {
        note.push("Jadwalnya dijeda. Lanjutkan dengan run.pause {\"paused\": false}".into());
    }
    if !window {
        note.push("Jadwal hanya berjalan selama aplikasi OpenKlip terbuka, termasuk di tray. Sekarang belum terbuka".into());
    }
    let shut: Vec<&str> = s.channels.iter().filter(|c| c.media_policy != MediaPolicy::YtDlpAllowed && s.automations.iter().any(|m| m.enabled && m.channels.contains(&c.id))).map(|c| c.name.as_str()).collect();
    if !shut.is_empty() {
        note.push(format!("Belum diizinkan mengambil video: {}. Pengguna yang harus menyalakannya di Pengaturan › Channel", shut.join(", ")));
    }
    if s.automations.iter().any(|m| m.enabled && !m.accounts.is_empty()) && s.publishing_enabled {
        note.push("Klipnya langsung diposting begitu selesai, karena Lewati revisi menyala".into());
    }
    let local: Vec<&str> = s.automations.iter().filter(|m| m.enabled && m.accounts.is_empty()).map(|m| m.name.as_str()).collect();
    if !local.is_empty() && s.own_posting() {
        note.push(format!("Belum punya akun tujuan, jadi klipnya hanya disimpan di komputer: {}", local.join(", ")));
    }
    json!({"automations":list,"minggu":week,"channel_tersedia":ch.iter().map(|c| &c.1).collect::<Vec<_>>(),"akun_tersedia":accounts.iter().map(|c| &c.1).collect::<Vec<_>>(),
        "sekarang":now.format("%Y-%m-%d %H:%M").to_string(),"tiap_menit":s.schedule_minutes,"catatan":note})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn opens_on_its_days_and_hours() {
        // 4 Januari 2027 hari Senin.
        let all = Automation::default();
        assert_eq!(all.open_since(t("2027-01-06 23:59")), Some(t("2027-01-06 00:00")));
        let m = Automation { days: vec![1], ..Default::default() };
        assert!(m.open_since(t("2027-01-04 00:00")).is_some() && m.open_since(t("2027-01-04 23:59")).is_some());
        assert!(m.open_since(t("2027-01-03 23:59")).is_none() && m.open_since(t("2027-01-05 00:00")).is_none());
        assert_eq!(m.next_open(t("2027-01-05 08:00")), Some(t("2027-01-11 00:00")));
        assert_eq!(m.next_open(t("2027-01-04 08:00")), Some(t("2027-01-11 00:00")));
        // Lewat tengah malam tetap milik hari mulainya.
        let n = Automation { days: vec![1], from: "22:00".into(), until: "02:00".into(), ..Default::default() };
        assert_eq!(n.open_since(t("2027-01-05 01:30")), Some(t("2027-01-04 22:00")));
        assert!(n.open_since(t("2027-01-04 01:30")).is_none() && n.open_since(t("2027-01-05 02:00")).is_none());
        let e = Automation { from: "18:00".into(), ..Default::default() };
        assert!(e.open_since(t("2027-01-04 17:59")).is_none() && e.open_since(t("2027-01-04 23:59")).is_some() && e.open_since(t("2027-01-05 00:00")).is_none());
        assert!(Automation { from: "7 pagi".into(), ..Default::default() }.check().is_err());
    }

    #[test]
    fn plans_a_week_in_one_call() {
        let mut s = Settings::default();
        s.accounts.insert("youtube".into(), vec!["yt:A".into()]);
        let acc = [("yt:A".to_string(), "Klip Satu".to_string()), ("yt:B".to_string(), "Klip Dua".to_string())];
        let week = json!({"automations":[
            {"channels":["windah"],"days":["Senin", "jum'at"],"per_day":2},
            {"channels":"DEANKT","days":"selasa","from":"18:00","until":"23:00","accounts":["klip dua"]},
            {"channels":["windah"],"days":["wednesday"]}]});
        s.automations = plan(&s, &acc, &week).unwrap();
        assert_eq!(s.automations.len(), 3);
        let (a, b, c) = (&s.automations[0], &s.automations[1], &s.automations[2]);
        assert_eq!((a.days.as_slice(), a.per_day, a.accounts.as_slice()), ([1, 5].as_slice(), 2, ["yt:A".to_string()].as_slice()));
        assert_eq!((b.days.as_slice(), b.from.as_str(), b.accounts.as_slice()), ([2].as_slice(), "18:00", ["yt:B".to_string()].as_slice()));
        assert!(a.channels == c.channels && a.id != c.id && a.enabled);
        s.validate().unwrap();
        // Dikirim ulang: tidak jadi ganda.
        assert_eq!(plan(&s, &acc, &week).unwrap(), s.automations);
        // Mengubah satu kolom saja tidak menyentuh yang lain.
        let m = plan(&s, &acc, &json!({"id":b.id,"days":["hari kerja"]})).unwrap();
        assert!(m[1].days == [1, 2, 3, 4, 5] && m[1].from == "18:00" && m[0] == s.automations[0]);
        assert_eq!(plan(&s, &acc, &json!({"channels":["luthfi"],"days":["setiap hari"],"replace":true})).unwrap().len(), 1);
        for bad in [json!({"channels":["tidak ada"]}), json!({"channels":["windah"],"days":["besok"]}), json!({"channels":["windah"],"from":"25:00"}), json!({"days":["senin"]}), json!({"id":"x"}), json!({"channels":["windah"],"accounts":["lain"]})] {
            assert!(plan(&s, &acc, &bad).is_err(), "{bad}");
        }
        let v = view(&s, &acc, t("2027-01-05 19:00"), true, false);
        assert_eq!(v["minggu"]["selasa"], json!(["DEANKT"]));
        assert!(v["automations"][1]["sedang_waktunya"] == true && v["automations"][0]["mulai_berikutnya"] == "2027-01-08 00:00");
        assert!(v["catatan"].to_string().contains("belum terbuka"));
    }
}
