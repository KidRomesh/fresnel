/* Bluetooth: your devices, one click each. */
import QtQuick
import QtQuick.Layouts
import org.kde.bluezqt as BluezQt
import org.kde.kcmutils as KCMUtils

Spot {
    id: blue

    readonly property bool on: BluezQt.Manager.bluetoothOperational
    readonly property var linked: BluezQt.Manager.connectedDevices
    readonly property var first: linked.length > 0 ? linked[0] : null
    here: BluezQt.Manager.adapters.length > 0 || BluezQt.Manager.bluetoothBlocked
    icon: linked.length > 0 ? "blue-on" : on ? "blue" : "blue-off"
    about: "Bluetooth"
    word: first?.name ?? ""

    property bool settled: false
    property int count: linked.length
    onCountChanged: {
        if (settled && count > 0) speak();
    }
    Timer {
        interval: 4000
        running: true
        onTriggered: blue.settled = true
    }
    function charge(device) {
        return device.battery ? device.battery.percentage + "%" : "";
    }
    function kind(device) {
        const said = { "audio-headset": "Headset", "audio-headphones": "Headphones", "audio-card": "Speaker", "input-keyboard": "Keyboard", "input-mouse": "Mouse", "input-gaming": "Controller", "input-tablet": "Tablet", "phone": "Phone", "computer": "Computer", "camera-photo": "Camera", "printer": "Printer" };
        return said[device.icon] ?? "";
    }
    function told(device) {
        const all = [kind(device), device.connected ? "connected" : "", charge(device) ? charge(device) + " battery" : ""].filter(t => t);
        return trouble[device.address] || all.join(", ").replace(/^./, c => c.toUpperCase()) || "Not connected";
    }

    // Kept here and not in the list: a PIN question from KDE closes the list,
    // and what was begun still has to be finished.
    property var going: ({})
    property var trouble: ({})
    function mark(device, on, why) {
        const g = Object.assign({}, going), t = Object.assign({}, trouble);
        if (on) g[device.address] = true;
        else delete g[device.address];
        if (why) t[device.address] = why;
        else delete t[device.address];
        going = g;
        trouble = t;
    }
    function link(device, yes) {
        if (going[device.address]) return;
        mark(device, true, "");
        const call = yes ? device.connectToDevice() : device.disconnectFromDevice();
        call.finished.connect(() => mark(device, false, call.error ? (yes ? "Couldn't connect. Is it on and near?" : "Couldn't disconnect") : ""));
    }
    function pair(device) {
        if (going[device.address]) return;
        mark(device, true, "");
        const call = device.pair();
        call.finished.connect(() => {
            if (call.error) {
                mark(device, false, "Pairing didn't work. Is it still in pairing mode?");
                return;
            }
            mark(device, false, "");
            // So that it comes back by itself the next time.
            device.trusted = true;
            link(device, true);
        });
    }
    function power(yes) {
        BluezQt.Manager.bluetoothBlocked = !yes;
        BluezQt.Manager.adapters.forEach(a => a.powered = yes);
    }

    sheet: Sheet {
        id: paper
        tone: blue
        Sheet.Title {
            tone: blue
            text: blue.first?.name ?? (blue.on ? "Nothing connected" : "Bluetooth is off")
            color: blue.first ? blue.lit : blue.ink
        }
        Sheet.Under {
            tone: blue
            visible: blue.first !== null
            text: blue.first ? blue.told(blue.first) : ""
        }
        Rule { tone: blue }
        Repeater {
            model: blue.on ? BluezQt.Manager.devices.filter(d => d.paired) : []
            Fold {
                id: one
                required property var modelData
                tone: blue
                page: paper
                key: modelData.address
                name: modelData.name
                more: blue.told(modelData)
                active: modelData.connected
                busy: blue.going[modelData.address] ?? false
                act: modelData.connected ? "Disconnect" : "Connect"
                onActed: blue.link(modelData, !modelData.connected)
                inside: ColumnLayout {
                    spacing: 4
                    Fact {
                        tone: blue
                        what: "Battery"
                        value: blue.charge(one.modelData)
                        visible: value !== ""
                    }
                    Fact {
                        tone: blue
                        what: "Address"
                        value: one.modelData.address
                    }
                    Entry {
                        tone: blue
                        name: "Connect by itself"
                        flips: true
                        on: one.modelData.trusted
                        onActed: one.modelData.trusted = !one.modelData.trusted
                    }
                    Field {
                        id: rename
                        tone: blue
                        grab: false
                        hint: "New name"
                        act: "Rename"
                        onSent: text => {
                            one.modelData.name = text;
                            rename.text = "";
                        }
                    }
                    Sure {
                        tone: blue
                        name: "Forget this device"
                        onYes: one.modelData.adapter.removeDevice(one.modelData)
                    }
                }
            }
        }
        Rule {
            tone: blue
            visible: blue.on
        }
        Fold {
            tone: blue
            page: paper
            key: "add"
            visible: blue.on
            name: "Add a device"
            word: open ? "Looking…" : ""
            inside: ColumnLayout {
                id: hunt
                spacing: 0
                property var eye: null
                Component.onCompleted: {
                    const a = BluezQt.Manager.usableAdapter;
                    if (a && !a.discovering) {
                        a.startDiscovery();
                        eye = a;
                    }
                }
                // Looking costs battery: only while this is open.
                Component.onDestruction: eye?.stopDiscovery()
                Sheet.Under {
                    tone: blue
                    text: "Switch the device to pairing mode. It shows up here."
                    wrapMode: Text.WordWrap
                    Layout.bottomMargin: 6
                }
                Repeater {
                    // Without a name there is no telling what it is.
                    model: BluezQt.Manager.devices.filter(d => !d.paired && d.name && !/^([0-9A-F]{2}[-:]){5}[0-9A-F]{2}$/i.test(d.name))
                    Entry {
                        required property var modelData
                        tone: blue
                        name: modelData.name
                        more: blue.trouble[modelData.address] || blue.kind(modelData)
                        busy: blue.going[modelData.address] ?? false
                        word: busy ? "…" : ""
                        act: "Pair"
                        onActed: blue.pair(modelData)
                        onClicked: blue.pair(modelData)
                    }
                }
            }
        }
        Entry {
            readonly property var own: BluezQt.Manager.usableAdapter
            tone: blue
            visible: own !== null && blue.on
            name: "Others can find this computer"
            flips: true
            on: own?.discoverable ?? false
            onActed: own.discoverable = !own.discoverable
        }
        Entry {
            tone: blue
            name: "Bluetooth"
            flips: true
            on: blue.on
            onActed: blue.power(!blue.on)
        }
        Rule { tone: blue }
        Entry {
            tone: blue
            name: "System Settings"
            word: "↗"
            onClicked: KCMUtils.KCMLauncher.openSystemSettings("kcm_bluetooth")
        }
    }
}
