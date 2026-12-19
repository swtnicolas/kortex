pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents3
import org.kde.kirigami as Kirigami
import "format.js" as Format

ColumnLayout {
    id: pane

    required property var monitor
    readonly property var d: monitor.listTab === "temp" && monitor.list ? monitor.list : ({ zones: [], fans: [] })
    readonly property bool showHidden: !!monitor.sections["fans:hidden"]
    readonly property int hiddenCount: d.fans.filter(fan => pane.monitor.unplugged(fan)).length
    readonly property var groups: {
        const zoneOf = fan => fan.zone || "Placa";
        const groups = d.zones.map(zone => ({ name: zone.name, zone: zone, fans: d.fans.filter(fan => zoneOf(fan) === zone.name) }));
        for (const fan of d.fans) {
            if (!groups.some(group => group.name === zoneOf(fan))) {
                groups.push({ name: zoneOf(fan), zone: null, fans: d.fans.filter(other => zoneOf(other) === zoneOf(fan)) });
            }
        }
        return groups;
    }

    spacing: Kirigami.Units.smallSpacing / 2

    PaneHeader {
        value: Format.celsius(pane.monitor.bar.temp)
        tint: pane.monitor.colors.temperature
        detail: "Máximo de CPU y GPU"
    }

    SectionTitle {
        text: "Componentes · máximo · promedio"
    }

    PlasmaComponents3.ScrollView {
        id: scroll
        Layout.fillWidth: true
        Layout.fillHeight: true
        contentWidth: availableWidth
        PlasmaComponents3.ScrollBar.horizontal.policy: PlasmaComponents3.ScrollBar.AlwaysOff

        ColumnLayout {
            width: scroll.availableWidth
            spacing: Kirigami.Units.smallSpacing / 2

            Repeater {
                model: pane.groups.length

                ColumnLayout {
                    id: group
                    required property int index
                    readonly property var entry: pane.groups[group.index] || ({ name: "", zone: null, fans: [] })
                    readonly property var zone: group.entry.zone
                    readonly property var sensors: group.zone && Array.isArray(group.zone.sensors) ? group.zone.sensors : []

                    Layout.fillWidth: true
                    Layout.topMargin: group.index > 0 ? Kirigami.Units.smallSpacing : 0
                    spacing: Kirigami.Units.smallSpacing / 2

                    DetailRow {
                        strong: true
                        name: group.entry.name === "Placa" && group.entry.fans.length > 0 ? "Placa y gabinete" : group.entry.name
                        nameColor: pane.monitor.colors.temperature
                        value: !group.zone ? ""
                            : group.zone.count > 1 ? Format.pair(Format.preciseCelsius(group.zone.max), Format.preciseCelsius(group.zone.average))
                            : Format.preciseCelsius(group.zone.max)
                        valueColor: pane.monitor.colors.temperature
                    }

                    Repeater {
                        model: group.sensors.length

                        DetailRow {
                            id: sensorRow
                            required property int index
                            readonly property var sensor: group.sensors[sensorRow.index] || ({})
                            stripe: sensorRow.index % 2 === 0
                            name: sensorRow.sensor.name ?? ""
                            note: sensorRow.sensor.input ?? ""
                            value: Format.preciseCelsius(sensorRow.sensor.value)
                        }
                    }

                    Repeater {
                        model: group.entry.fans.length

                        DetailRow {
                            id: fanRow
                            required property int index
                            readonly property var fan: group.entry.fans[fanRow.index] || ({})
                            readonly property bool unplugged: pane.monitor.unplugged(fanRow.fan)
                            visible: !fanRow.unplugged || pane.showHidden
                            stripe: (group.sensors.length + group.entry.fans.slice(0, fanRow.index).filter(fan => pane.showHidden || !pane.monitor.unplugged(fan)).length) % 2 === 0
                            name: pane.monitor.fanName(fanRow.fan)
                            value: fanRow.unplugged ? "Sin conectar"
                                : fanRow.fan.rpm === 0 ? (Format.known(fanRow.fan.percent) ? Format.pair("Parado", Format.percent(fanRow.fan.percent)) : "Parado")
                                : Format.known(fanRow.fan.percent) ? Format.pair(Format.number(fanRow.fan.rpm, "RPM"), Format.percent(fanRow.fan.percent))
                                : Format.number(fanRow.fan.rpm, "RPM")
                            valueColor: fanRow.unplugged ? Kirigami.Theme.disabledTextColor : Kirigami.Theme.textColor
                        }
                    }
                }
            }
        }
    }

    PlasmaComponents3.ToolButton {
        visible: pane.hiddenCount > 0
        text: pane.showHidden ? "Ocultar sin conectar" : "Mostrar ocultos (" + pane.hiddenCount + ")"
        focusPolicy: Qt.NoFocus
        onClicked: pane.monitor.toggleSection("fans:hidden")
    }
}
