import QtQuick
import openklip

Text {
    property bool dim: false
    property bool bold: false
    color: dim ? Theme.dim : Theme.text
    font.family: Theme.font
    font.pixelSize: 14
    font.weight: bold ? Font.DemiBold : Font.Normal
    wrapMode: Text.Wrap
    textFormat: Text.PlainText
}
