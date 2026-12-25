/* The network: where you are, what else is near. */
import QtQuick
import QtQuick.Layouts
import org.kde.kcmutils as KCMUtils
import org.kde.plasma.networkmanagement as PlasmaNM

Spot {
    id: wifi

    readonly property bool radio: enabled.wirelessEnabled
    readonly property bool hasRadio: devices.wirelessDeviceAvailable
    here: hasRadio || devices.wiredDeviceAvailable || devices.modemDeviceAvailable
    icon: {
        if (home === "") return hasRadio ? (radio ? "wifi-0" : "wifi-off") : "wired";
        if (signalNow < 0) return "wired";
        // KDE's scale: 2 is a page to log in on, 3 is a network that leads nowhere.
        return status.connectivity === 2 || status.connectivity === 3 ? "wifi-lost" : "wifi-" + bars(signalNow);
    }
    function bars(signal) {
        return signal > 66 ? 3 : signal > 33 ? 2 : 1;
    }
    about: "Network"

    // The one you are on: a cable or a Wi-Fi network, not a VPN on top.
    property string home: ""
    word: home || "Offline"
    property bool settled: false
    onHomeChanged: if (settled) speak()
    Timer {
        interval: 4000
        running: true
        onTriggered: wifi.settled = true
    }

    function strength(signal) {
        return signal > 66 ? "Strong" : signal > 33 ? "Good" : "Weak";
    }

    PlasmaNM.NetworkStatus { id: status }
    PlasmaNM.EnabledConnections { id: enabled }
    PlasmaNM.AvailableDevices { id: devices }
    PlasmaNM.Handler {
        id: hand
        onConnectionActivationFailed: (path, message) => wifi.trouble = { path: path, text: message || "Couldn't connect" }
        onWifiCodeReceived: (data, ssid, password) => wifi.card = { data: data, ssid: ssid, password: password ?? "" }
    }
    property var trouble: null
    // What a phone scans to join; only while it is being shown.
    property var card: null
    onOpenChanged: if (!open) card = null
    PlasmaNM.NetworkModel { id: every }
    PlasmaNM.AppletProxyModel {
        id: near
        sourceModel: every
    }
    function rate(bytes) {
        return bytes < 1000 ? Math.round(bytes) + " B/s" : bytes < 1e6 ? Math.round(bytes / 1000) + " kB/s" : (bytes / 1e6).toFixed(1) + " MB/s";
    }
    function isWifi(m) {
        return m.Type === PlasmaNM.Enums.Wireless;
    }
    function isFree(m) {
        return m.SecurityType === PlasmaNM.Enums.NoneSecurity || m.SecurityType === PlasmaNM.Enums.OWE;
    }
    // These need one password; anything else has a form of its own.
    function isSimple(m) {
        return [PlasmaNM.Enums.StaticWep, PlasmaNM.Enums.WpaPsk, PlasmaNM.Enums.Wpa2Psk, PlasmaNM.Enums.SAE].includes(m.SecurityType);
    }
    function told(m) {
        if (trouble && trouble.path === m.ConnectionPath && m.ConnectionPath) return trouble.text;
        if (m.ConnectionState === PlasmaNM.Enums.Activating) return m.DeviceState || "Connecting";
        const all = isWifi(m) ? [strength(m.Signal), isFree(m) ? "open" : m.SecurityTypeString] : [m.Type === PlasmaNM.Enums.Vpn ? "VPN" : m.Type === PlasmaNM.Enums.Wired ? "Cable" : ""];
        if (m.Uuid) all.push("saved");
        return all.filter(t => t).join(", ").replace(/^./, c => c.toUpperCase());
    }
    function join(m) {
        trouble = null;
        if (m.Uuid) {
            hand.activateConnection(m.ConnectionPath, m.DevicePath, m.SpecificPath);
        } else {
            hand.addAndActivateConnection(m.DevicePath, m.SpecificPath);
        }
    }

    // Watches which one is on, open or not.
    Instantiator {
        id: watch
        model: near
        delegate: QtObject {
            required property var model
            readonly property bool on: model.ConnectionState === PlasmaNM.Enums.Activated && (model.Type === PlasmaNM.Enums.Wireless || model.Type === PlasmaNM.Enums.Wired)
            onOnChanged: Qt.callLater(wifi.find)
        }
        onObjectAdded: Qt.callLater(wifi.find)
        onObjectRemoved: Qt.callLater(wifi.find)
    }
    // The line of the one you are on, with everything KDE knows about it.
    property var now: null
    readonly property int signalNow: now && now.model.Type === PlasmaNM.Enums.Wireless ? now.model.Signal : -1
    function find() {
        for (let i = 0; i < watch.count; ++i) {
            const o = watch.objectAt(i);
            if (o?.on) {
                home = o.model.ItemUniqueName;
                now = o;
                return;
            }
        }
        home = "";
        now = null;
    }

    // Everything KDE can tell about a connection, in small print.
    component Facts: ColumnLayout {
        id: facts
        property var from
        required property Item tone
        Layout.fillWidth: true
        spacing: 4
        Repeater {
            model: facts.from ?? null
            Fact {
                required property bool isSection
                required property string detailLabel
                required property string detailValue
                visible: !isSection && detailValue !== ""
                tone: facts.tone
                what: detailLabel
                value: detailValue
            }
        }
    }

    sheet: Sheet {
        id: paper
        tone: wifi
        Component.onCompleted: {
            wifi.find();
            if (wifi.radio) hand.requestScan();
        }

        Sheet.Title {
            tone: wifi
            text: wifi.home || (wifi.radio || !wifi.hasRadio ? "Not connected" : "Wi-Fi is off")
            color: wifi.home ? wifi.lit : wifi.ink
        }
        Sheet.Under {
            tone: wifi
            // KDE's scale: 2 is a page to log in on, 3 is a network that leads nowhere.
            readonly property string but: status.connectivity === 2 ? "You need to log in" : status.connectivity === 3 ? "No internet here" : ""
            text: wifi.home === "" ? "" : but || (wifi.signalNow < 0 ? "Connected by cable" : "Connected, " + wifi.strength(wifi.signalNow).toLowerCase() + " signal")
            visible: text !== ""
        }
        Entry {
            tone: wifi
            visible: status.connectivity === 2
            active: true
            name: "Open the login page"
            word: "↗"
            onClicked: Qt.openUrlExternally(status.networkCheckUrl)
        }
        Rule { tone: wifi }
        Fold {
            tone: wifi
            page: paper
            key: "now"
            visible: wifi.now !== null
            name: "This connection"
            more: open ? "" : "Speed, address, share"
            act: "Disconnect"
            onActed: hand.deactivateConnection(wifi.now.model.ConnectionPath, wifi.now.model.DevicePath)
            inside: ColumnLayout {
                id: mine
                spacing: 4
                readonly property string port: wifi.now?.model.DevicePath ?? ""
                property real had: 0
                property real sent: 0
                property real down: 0
                property real up: 0
                // KDE counts only while somebody looks.
                Component.onCompleted: every.setDeviceStatisticsRefreshRateMs(port, 2000)
                Component.onDestruction: {
                    every.setDeviceStatisticsRefreshRateMs(port, 0);
                    wifi.card = null;
                }
                Timer {
                    interval: 2000
                    repeat: true
                    running: true
                    triggeredOnStart: true
                    onTriggered: {
                        const m = wifi.now?.model;
                        if (!m) return;
                        const a = Number(m.RxBytes), b = Number(m.TxBytes);
                        mine.down = mine.had > 0 ? Math.max(0, a - mine.had) / 2 : 0;
                        mine.up = mine.sent > 0 ? Math.max(0, b - mine.sent) / 2 : 0;
                        mine.had = a;
                        mine.sent = b;
                    }
                }
                Fact {
                    tone: wifi
                    what: "Right now"
                    value: "↓ " + wifi.rate(mine.down) + "   ↑ " + wifi.rate(mine.up)
                }
                Facts { tone: wifi; from: wifi.now?.model.ConnectionDetailsModel }
                Entry {
                    tone: wifi
                    visible: wifi.now !== null && wifi.isWifi(wifi.now.model) && (wifi.isFree(wifi.now.model) || wifi.isSimple(wifi.now.model))
                    name: wifi.card ? "Hide the code" : "Share with a phone"
                    more: wifi.card ? "" : "Shows a code and the password"
                    onClicked: {
                        if (wifi.card) {
                            wifi.card = null;
                        } else {
                            const m = wifi.now.model;
                            hand.requestWifiCode(m.ConnectionPath, m.Ssid, m.SecurityType);
                        }
                    }
                }
                Loader {
                    Layout.alignment: Qt.AlignHCenter
                    visible: active
                    active: (wifi.card?.data ?? "") !== ""
                    source: active ? "Code.qml" : ""
                    onLoaded: item.content = wifi.card.data
                }
                Fact {
                    tone: wifi
                    visible: (wifi.card?.password ?? "") !== ""
                    what: "Password"
                    value: wifi.card?.password ?? ""
                }
                Sure {
                    tone: wifi
                    name: "Forget this network"
                    onYes: hand.removeConnection(wifi.now.model.ConnectionPath)
                }
            }
        }
        // A handful can be read; for a whole block of flats there is a search.
        Loader {
            Layout.fillWidth: true
            visible: active
            active: wifi.radio && watch.count > 9
            sourceComponent: Field {
                tone: wifi
                grab: false
                hint: "Search networks"
                onTextChanged: paper.sought = text.toLowerCase()
            }
        }
        property string sought: ""
        Repeater {
            id: others
            model: near
            Fold {
                id: one
                required property var model
                readonly property bool on: model.ConnectionState === PlasmaNM.Enums.Activated
                readonly property bool asks: !model.Uuid && wifi.isWifi(model) && wifi.isSimple(model)
                tone: wifi
                page: paper
                key: "net" + (model.Uuid || model.SpecificPath || model.ItemUniqueName)
                visible: !(on && model.ItemUniqueName === wifi.home) && (paper.sought === "" || String(model.ItemUniqueName).toLowerCase().includes(paper.sought))
                picture: wifi.isWifi(model) ? "wifi-" + wifi.bars(model.Signal) : model.Type === PlasmaNM.Enums.Vpn ? "vpn" : "wired"
                name: model.ItemUniqueName
                more: wifi.told(model)
                active: on
                busy: model.ConnectionState === PlasmaNM.Enums.Activating || model.ConnectionState === PlasmaNM.Enums.Deactivating
                word: busy ? "…" : ""
                act: on ? "Disconnect" : open && asks ? "" : "Connect"
                onActed: {
                    if (on) {
                        hand.deactivateConnection(model.ConnectionPath, model.DevicePath);
                    } else if (asks) {
                        if (!open) flip();
                    } else {
                        wifi.join(model);
                    }
                }
                inside: ColumnLayout {
                    spacing: 6
                    // The list keeps still while you type.
                    function hold(yes) {
                        for (let i = 0; i < others.count; ++i) {
                            if (others.itemAt(i) === one) near.setData(near.index(i, 0), yes, PlasmaNM.NetworkModel.DelayModelUpdatesRole);
                        }
                    }
                    Component.onCompleted: if (one.asks) hold(true)
                    Component.onDestruction: if (one) hold(false)
                    Loader {
                        Layout.fillWidth: true
                        active: one.asks
                        visible: active
                        sourceComponent: Field {
                            tone: wifi
                            secret: true
                            hint: "Password"
                            act: "Connect"
                            onSent: text => {
                                // Shorter ones can't be right.
                                const least = one.model.SecurityType === PlasmaNM.Enums.StaticWep ? 5 : 8;
                                if (text.length < least) {
                                    brief.visible = true;
                                    return;
                                }
                                wifi.trouble = null;
                                hand.addAndActivateConnection(one.model.DevicePath, one.model.SpecificPath, text);
                                one.flip();
                            }
                        }
                    }
                    Sheet.Under {
                        id: brief
                        tone: wifi
                        visible: false
                        text: "That is too short for this network."
                    }
                    Facts { tone: wifi; from: one.model.ConnectionDetailsModel }
                    Sure {
                        tone: wifi
                        visible: one.model.Uuid !== "" && wifi.isWifi(one.model)
                        name: "Forget this network"
                        onYes: hand.removeConnection(one.model.ConnectionPath)
                    }
                }
            }
        }
        Rule {
            tone: wifi
            visible: wifi.hasRadio && others.count > 1
        }
        Entry {
            tone: wifi
            visible: wifi.hasRadio && !PlasmaNM.Configuration.airplaneModeEnabled
            name: "Wi-Fi"
            flips: true
            on: wifi.radio
            onActed: hand.enableWireless(!wifi.radio)
        }
        Fold {
            tone: wifi
            page: paper
            key: "spot"
            visible: hand.hotspotSupported && wifi.radio
            name: "Hotspot"
            more: hand.hotspotActive ? "Others can join “" + PlasmaNM.Configuration.hotspotName + "”" : "Shares your internet with other devices"
            flips: true
            on: hand.hotspotActive
            onActed: hand.hotspotActive ? hand.stopHotspot() : hand.createHotspot()
            inside: ColumnLayout {
                spacing: 4
                Fact {
                    tone: wifi
                    what: "Name"
                    value: PlasmaNM.Configuration.hotspotName
                }
                Fact {
                    tone: wifi
                    visible: value !== ""
                    what: "Password"
                    value: PlasmaNM.Configuration.hotspotPassword
                }
                Sheet.Under {
                    tone: wifi
                    visible: !hand.hotspotActive
                    wrapMode: Text.WordWrap
                    text: "With only one Wi-Fi card this ends your own Wi-Fi."
                }
            }
        }
        Entry {
            tone: wifi
            visible: wifi.hasRadio || devices.modemDeviceAvailable
            name: "Airplane mode"
            flips: true
            on: PlasmaNM.Configuration.airplaneModeEnabled
            onActed: {
                const to = !on;
                hand.enableAirplaneMode(to);
                PlasmaNM.Configuration.airplaneModeEnabled = to;
            }
        }
        Rule { tone: wifi }
        Entry {
            tone: wifi
            name: "System Settings"
            word: "↗"
            onClicked: KCMUtils.KCMLauncher.openSystemSettings("kcm_networkmanagement")
        }
    }
}
