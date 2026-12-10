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

    function ask() {
        aboutText.text = holder.player.about_text()
        updateStatus = ""
        downloadUrl = ""
        aboutDialog.open()
    }

    function checkUpdates() {
        updateStatus = qsTr("Checking for updates...")
        downloadUrl = ""
        const xhr = new XMLHttpRequest()
        xhr.open("GET", "https://api.github.com/repos/KurosagiStar/rvp-Lite/releases/latest")
        xhr.setRequestHeader("Accept", "application/vnd.github+json")
        xhr.setRequestHeader("User-Agent", "RVP-Lite")
        xhr.onreadystatechange = function() {
            if (xhr.readyState !== XMLHttpRequest.DONE)
                return
            if (xhr.status === 200) {
                try {
                    const data = JSON.parse(xhr.responseText)
                    const latest = (data.tag_name || "").replace(/^v/, "")
                    const current = (aboutText.text.match(/0\.1\.0[^\s\n]*/) || [""])[0]
                    let assetUrl = data.html_url || "https://github.com/KurosagiStar/rvp-Lite/releases/latest"
                    if (data.assets) {
                        for (const a of data.assets) {
                            if (a.name && a.name.endsWith("-setup.exe")) {
                                assetUrl = a.browser_download_url
                                break
                            }
                        }
                    }
                    if (latest !== "" && latest !== current) {
                        updateStatus = qsTr("Update available: v%1").arg(latest)
                        downloadUrl = assetUrl
                    } else {
                        updateStatus = qsTr("You are on the latest version.")
                    }
                } catch (e) {
                    updateStatus = qsTr("Could not read release info.")
                }
            } else {
                updateStatus = qsTr("Could not check for updates (HTTP %1).").arg(xhr.status)
            }
        }
        xhr.send()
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
                    text: qsTr("Check for Updates")
                    onClicked: holder.checkUpdates()
                }
                Button {
                    visible: holder.downloadUrl !== ""
                    text: qsTr("Download Update")
                    onClicked: Qt.openUrlExternally(holder.downloadUrl)
                }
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
