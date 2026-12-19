import QtQuick
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents3
import org.kde.kirigami as Kirigami

Item {
    id: row

    property string name
    property string note
    property bool strong: false
    property bool stripe: false
    property string value
    property color swatch: "transparent"
    property color valueColor: Kirigami.Theme.textColor
    property color nameColor: Kirigami.Theme.textColor

    Layout.fillWidth: true
    implicitWidth: line.implicitWidth + Kirigami.Units.smallSpacing * 2
    implicitHeight: line.implicitHeight + 2

    HoverHandler {
        id: hover
    }

    Rectangle {
        anchors.fill: parent
        visible: row.stripe || hover.hovered
        radius: Kirigami.Units.cornerRadius
        color: Qt.alpha(Kirigami.Theme.textColor, hover.hovered ? 0.10 : 0.05)
    }

    RowLayout {
        id: line
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: Kirigami.Units.smallSpacing
        anchors.rightMargin: Kirigami.Units.smallSpacing
        anchors.verticalCenter: parent.verticalCenter
        spacing: Kirigami.Units.smallSpacing

        Rectangle {
            visible: row.swatch.a > 0
            implicitWidth: Kirigami.Units.smallSpacing * 2
            implicitHeight: implicitWidth
            radius: 2
            color: row.swatch
        }

        PlasmaComponents3.Label {
            text: row.name
            color: row.nameColor
            elide: Text.ElideRight
            font.weight: row.strong ? Font.Medium : Font.Normal
        }

        PlasmaComponents3.Label {
            visible: row.note !== ""
            text: row.note
            color: Kirigami.Theme.disabledTextColor
            elide: Text.ElideRight
        }

        Item {
            Layout.fillWidth: true
        }

        PlasmaComponents3.Label {
            text: row.value
            color: row.valueColor
            font.features: { "tnum": 1 }
            font.weight: row.strong ? Font.Medium : Font.Normal
        }
    }
}
