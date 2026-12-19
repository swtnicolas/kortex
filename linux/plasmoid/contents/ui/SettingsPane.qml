import QtQuick
import QtQuick.Layouts
import org.kde.plasma.plasmoid
import org.kde.plasma.components as PlasmaComponents3
import org.kde.plasma.workspace.dbus as DBus
import org.kde.kirigami as Kirigami
import "format.js" as Format

ColumnLayout {
    id: pane

    required property var monitor
    readonly property real barCost: 0.1
    readonly property real detailFixed: 0.25
    readonly property real detailList: 0.4
    readonly property var intervals: monitor.intervals.map(seconds => ({ key: seconds, text: seconds + " s" }))
    property var fans: []

    spacing: Kirigami.Units.smallSpacing / 2

    Component.onCompleted: pane.monitor.call("List", "(ssu)", [new DBus.string("temp"), new DBus.string(""), new DBus.uint32(0)], text => {
        const value = JSON.parse(text);
        pane.fans = Array.isArray(value.fans) ? value.fans.filter(fan => !!fan.id) : [];
    })

    SectionTitle {
        text: "Actualizar la barra cada"
    }

    Segmented {
        Layout.fillWidth: true
        options: pane.intervals
        current: Plasmoid.configuration.barInterval
        onPicked: value => Plasmoid.configuration.barInterval = value
    }

    PlasmaComponents3.Label {
        color: Kirigami.Theme.disabledTextColor
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        text: Format.cost(pane.barCost / Plasmoid.configuration.barInterval)
    }

    SectionTitle {
        text: "Actualizar el detalle cada"
    }

    Segmented {
        Layout.fillWidth: true
        options: pane.intervals
        current: Plasmoid.configuration.detailInterval
        onPicked: value => Plasmoid.configuration.detailInterval = value
    }

    PlasmaComponents3.Label {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: Kirigami.Theme.disabledTextColor
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        text: Format.cost(pane.detailFixed + pane.detailList / Plasmoid.configuration.detailInterval) + " con la lista de RAM abierta"
    }

    SectionTitle {
        visible: pane.fans.length > 0
        text: "Nombres de los ventiladores"
    }

    PlasmaComponents3.ScrollView {
        id: nameScroll
        Layout.fillWidth: true
        Layout.fillHeight: true
        contentWidth: availableWidth
        PlasmaComponents3.ScrollBar.horizontal.policy: PlasmaComponents3.ScrollBar.AlwaysOff

        ColumnLayout {
            width: nameScroll.availableWidth
            spacing: Kirigami.Units.smallSpacing / 2

            Repeater {
                model: pane.fans.length

                RowLayout {
                    id: fanRow
                    required property int index
                    readonly property var fan: pane.fans[fanRow.index] || ({})

                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing

                    PlasmaComponents3.TextField {
                        Layout.fillWidth: true
                        placeholderText: fanRow.fan.name ?? ""
                        text: {
                            const name = pane.monitor.fanName(fanRow.fan);
                            return name === fanRow.fan.name ? "" : name;
                        }
                        onTextEdited: pane.monitor.setFanName(fanRow.fan.id, text)
                    }

                    PlasmaComponents3.Label {
                        id: rpmLabel
                        Layout.preferredWidth: Math.ceil(widest.advanceWidth)
                        horizontalAlignment: Text.AlignRight
                        color: Kirigami.Theme.disabledTextColor
                        font.features: { "tnum": 1 }
                        text: pane.monitor.unplugged(fanRow.fan) ? "Sin conectar" : Format.number(fanRow.fan.rpm, "RPM")

                        TextMetrics {
                            id: widest
                            font: rpmLabel.font
                            text: "Sin conectar"
                        }
                    }
                }
            }
        }
    }

    PlasmaComponents3.Label {
        Layout.topMargin: Kirigami.Units.largeSpacing
        color: Kirigami.Theme.disabledTextColor
        text: Plasmoid.metaData.name + " " + Plasmoid.metaData.version
    }
}
