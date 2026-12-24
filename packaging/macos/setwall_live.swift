import AppKit
import AVFoundation

guard CommandLine.arguments.count > 1 else { exit(1) }
let url = URL(fileURLWithPath: CommandLine.arguments[1])

let app = NSApplication.shared
app.setActivationPolicy(.accessory)

var windows: [NSWindow] = []
var loopers: [AVPlayerLooper] = []

for screen in NSScreen.screens {
    let win = NSWindow(
        contentRect: screen.frame,
        styleMask: .borderless,
        backing: .buffered,
        defer: false,
        screen: screen
    )
    win.level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.desktopWindow)))
    win.collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle]
    win.ignoresMouseEvents = true
    win.backgroundColor = .black

    let item = AVPlayerItem(url: url)
    let player = AVQueuePlayer(playerItem: item)
    player.isMuted = true
    let looper = AVPlayerLooper(player: player, templateItem: item)

    let layer = AVPlayerLayer(player: player)
    layer.frame = win.contentView!.bounds
    layer.videoGravity = .resizeAspectFill
    layer.autoresizingMask = [.layerWidthSizable, .layerHeightSizable]

    win.contentView?.wantsLayer = true
    win.contentView?.layer = layer
    win.orderFrontRegardless()
    player.play()

    windows.append(win)
    loopers.append(looper)
}

app.run()
