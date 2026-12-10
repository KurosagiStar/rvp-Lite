// The About box (F1), loaded on first use.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Rvp
import RvpNative

Item {
    id: holder
    required property Player player
    readonly property alias dialog: aboutDialog

    property string updateStatus: ""
    property string downloadUrl: ""
    property double downloadSize: 0
    property bool downloading: false
    property real downloadProgress: 0

    function ask() {
        aboutText.text = holder.player.about_text()
        updateStatus = ""
        downloadUrl = ""
        downloadSize = 0
        downloading = false
        downloadProgress = 0
        progressTimer.stop()
        aboutDialog.open()
    }

    Timer {
        id: progressTimer
        interval: 150
        repeat: true
        onTriggered: {
            const p = holder.player.update_download_progress()
            if (p >= 2.0) {
                progressTimer.stop()
                holder.downloadProgress = 1.0
                holder.updateStatus = qsTr("Launching installer...")
                holder.player.launch_update_installer()
                Qt.quit()
            } else if (p < 0) {
                progressTimer.stop()
                holder.downloading = false
                holder.updateStatus = qsTr("Download failed.")
            } else {
                holder.downloadProgress = p
                holder.updateStatus = qsTr("Downloading update... %1%").arg(Math.round(p * 100))
            }
        }
    }

    function checkUpdates() {
        updateStatus = qsTr("Checking for updates...")
        downloadUrl = ""
        downloadSize = 0
        const raw = holder.player.check_updates_json()
        if (raw === "") {
            updateStatus = qsTr("Could not check for updates.")
            return
        }
        try {
            const data = JSON.parse(raw)
            const latest = (data.tag_name || "").replace(/^v/, "")
            const current = (aboutText.text.match(/0\.1\.0[^\s\n+]*/) || [""])[0]
            let assetUrl = data.html_url || "https://github.com/KurosagiStar/rvp-Lite/releases/latest"
            let assetSize = 0
            if (data.assets) {
                for (const a of data.assets) {
                    if (a.name && a.name.endsWith("-setup.exe")) {
                        assetUrl = a.browser_download_url
                        assetSize = a.size || 0
                        break
                    }
                }
            }
            if (latest !== "" && latest !== current) {
                updateStatus = qsTr("Update available: v%1").arg(latest)
                downloadUrl = assetUrl
                downloadSize = assetSize
            } else {
                updateStatus = qsTr("You are on the latest version.")
            }
        } catch (e) {
            updateStatus = qsTr("Could not read release info.")
        }
    }

    Dialog {
        // Over the Direct3D 11 renderer's native video window only a
        // window of its own shows (D4).
        popupType: Tools.native_video ? Popup.Window : Popup.Item
        id: aboutDialog
        title: qsTr("About RVP")
        modal: true
        anchors.centerIn: parent
        standardButtons: Dialog.Ok
        contentItem: ColumnLayout {
            spacing: 12
            // RVP's wordmark (D10), dark letters on a light dialog.
            Image {
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredHeight: 48
                Layout.preferredWidth: Math.round(48 * implicitWidth / Math.max(1, implicitHeight))
                source: aboutDialog.palette.window.hslLightness > 0.5
                        ? "qrc:/qt/qml/Rvp/look/logo/wordmark-dark.png"
                        : "qrc:/qt/qml/Rvp/look/logo/wordmark-light.png"
                fillMode: Image.PreserveAspectFit
                smooth: true
                mipmap: true
            }
            Label {
                id: aboutText
                textFormat: Text.PlainText
                Layout.preferredWidth: 360
                wrapMode: Text.Wrap
            }
            Label {
                text: qsTr("Plays through libmpv and draws PotPlayer's skins; PotPlayer's and SVP's files are read where they are installed.")
                Layout.preferredWidth: 360
                wrapMode: Text.Wrap
                opacity: 0.7
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Button {
                    enabled: !holder.downloading
                    text: qsTr("Check for Updates")
                    onClicked: holder.checkUpdates()
                }
                Button {
                    visible: holder.downloadUrl !== "" && !holder.downloading
                    text: qsTr("Install Update")
                    onClicked: {
                        if (holder.player.start_update_download(holder.downloadUrl, holder.downloadSize)) {
                            holder.downloading = true
                            holder.downloadProgress = 0
                            holder.updateStatus = qsTr("Downloading update... %1%").arg(0)
                            progressTimer.start()
                        } else {
                            Qt.openUrlExternally(holder.downloadUrl)
                        }
                    }
                }
            }
            ProgressBar {
                visible: holder.downloading
                Layout.fillWidth: true
                from: 0
                to: 1
                value: holder.downloadProgress
            }
            Label {
                visible: holder.updateStatus !== ""
                text: holder.updateStatus
                Layout.preferredWidth: 360
                wrapMode: Text.Wrap
            }
        }
    }
}
