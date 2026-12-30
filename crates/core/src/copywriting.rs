//! Judul natural, deskripsi pendek, dan hashtag relevan.

use crate::timeline::Plan;

pub struct ClipCopy {
    pub title: String,
    pub description: String,
    pub hashtags: Vec<String>,
}

fn clean_source_title(t: &str) -> String {
    let mut s = t.to_string();
    // buang bagian dalam kurung siku dan setelah pemisah umum
    while let (Some(a), Some(b)) = (s.find('['), s.find(']')) {
        if b > a {
            s.replace_range(a..=b, " ");
        } else {
            break;
        }
    }
    for sep in ['|', '#'] {
        if let Some(i) = s.find(sep) {
            s.truncate(i);
        }
    }
    let s: String = s.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace() || "!?.,'-:&".contains(*c)).collect();
    let words: Vec<&str> = s.split_whitespace().filter(|w| !w.eq_ignore_ascii_case("live")).collect();
    words.join(" ")
}

fn truncate_chars(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let cut: String = s.chars().take(n).collect();
    match cut.rfind(' ') {
        Some(i) if i > n / 2 => cut[..i].to_string(),
        _ => cut,
    }
}

pub(crate) fn tag(s: &str) -> String {
    let t: String = s.trim_start_matches('#').chars().filter(|c| c.is_alphanumeric()).collect();
    format!("#{}", t.to_lowercase())
}

pub fn build(plan: &Plan, source_title: &str, channel_name: &str, source_id: Option<&str>, channel_tags: &[String]) -> ClipCopy {
    let title = match plan.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => truncate_chars(t, 90),
        None => {
            let base = clean_source_title(source_title);
            let hook = plan.hook.trim().trim_end_matches(['!', '.']);
            if base.is_empty() {
                truncate_chars(&format!("{hook} | {channel_name}"), 90)
            } else {
                truncate_chars(&format!("{hook} — {base}"), 90)
            }
        }
    };
    let mut description = plan
        .description
        .clone()
        .filter(|d| !d.trim().is_empty())
        .or_else(|| plan.summary.clone())
        .unwrap_or_else(|| format!("Momen seru dari live {channel_name}."));
    if !source_title.is_empty() {
        description.push_str(&format!("\n\nDari live: {}", source_title.trim()));
    }
    if let Some(id) = source_id {
        description.push_str(&format!("\nSumber: https://youtu.be/{id}"));
    }
    let mut hashtags: Vec<String> = vec![];
    for h in plan.hashtags.iter().chain(channel_tags.iter()).map(|h| tag(h)) {
        if h.len() > 1 && h != "#shorts" && !hashtags.contains(&h) && hashtags.len() < 5 {
            hashtags.push(h);
        }
    }
    hashtags.push("#shorts".into());
    ClipCopy { title, description, hashtags }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn builds_copy() {
        let p = Plan { hook: "Akhirnya menang juga!".into(), hashtags: vec!["Gaming".into()], ..Default::default() };
        let c = build(&p, "🔴 LIVE [HARI 3] Main Horor Bareng | #windah", "Windah Basudara", Some("abc"), &["windahbasudara".into()]);
        assert_eq!(c.title, "Akhirnya menang juga — Main Horor Bareng");
        assert_eq!(c.hashtags, vec!["#gaming", "#windahbasudara", "#shorts"]);
        assert!(c.description.contains("youtu.be/abc"));
    }
}
