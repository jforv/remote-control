import AVFoundation
import MediaPlayer
import Tauri
import UIKit

final class VolumeKeysPlugin: Plugin {
    private var interceptEnabled = true
    private var volumeObserver: NSKeyValueObservation?
    private var anchorVolume: Float = 0.5
    private var hiddenVolumeView: MPVolumeView?

    override func load(webview: WKWebView) {
        super.load(webview: webview)
        setupAudioSessionAndObserver()
    }

    @objc public func setInterceptEnabled(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(InterceptArgs.self)
        interceptEnabled = args.interceptEnabled
        invoke.resolve()
    }

    @objc public func triggerHaptic(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(HapticArgs.self)
        DispatchQueue.main.async {
            switch args.pattern {
            case "NextSlideTick":
                let gen = UIImpactFeedbackGenerator(style: .medium)
                gen.impactOccurred()
            case "PrevSlideDoubleTick":
                let gen = UIImpactFeedbackGenerator(style: .light)
                gen.impactOccurred()
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.08) {
                    gen.impactOccurred()
                }
            case "BlankHeavyPulse":
                let gen = UINotificationFeedbackGenerator()
                gen.notificationOccurred(.warning)
            default:
                break
            }
        }
        invoke.resolve()
    }

    private func setupAudioSessionAndObserver() {
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.ambient, options: [.mixWithOthers])
        try? session.setActive(true)

        DispatchQueue.main.async { [weak self] in
            guard let self = self else { return }
            let view = MPVolumeView(frame: CGRect(x: -2000, y: -2000, width: 1, height: 1))
            if let window = UIApplication.shared.windows.first {
                window.addSubview(view)
            }
            self.hiddenVolumeView = view
            self.setSystemVolume(self.anchorVolume)
        }

        volumeObserver = session.observe(\.outputVolume, options: [.new, .old]) { [weak self] _, change in
            guard let self = self, self.interceptEnabled else { return }
            guard let newVal = change.newValue, abs(newVal - self.anchorVolume) > 0.001 else { return }

            let nowMs = UInt64(Date().timeIntervalSince1970 * 1000)
            let isUp = newVal > self.anchorVolume
            self.setSystemVolume(self.anchorVolume)

            if isUp {
                self.trigger("volume-key-event", data: ["UpDown": ["timestamp_ms": nowMs]])
                self.trigger("volume-key-event", data: ["UpRelease": ["timestamp_ms": nowMs + 40]])
            } else {
                self.trigger("volume-key-event", data: ["DownDown": ["timestamp_ms": nowMs]])
                self.trigger("volume-key-event", data: ["DownRelease": ["timestamp_ms": nowMs + 40]])
            }
        }
    }

    private func setSystemVolume(_ value: Float) {
        DispatchQueue.main.async { [weak self] in
            guard let slider = self?.hiddenVolumeView?.subviews.compactMap({ $0 as? UISlider }).first else {
                return
            }
            slider.value = value
        }
    }

    struct InterceptArgs: Decodable {
        let interceptEnabled: Bool
    }

    struct HapticArgs: Decodable {
        let pattern: String
    }
}

@_cdecl("init_plugin_volume_keys")
func initPlugin() -> Plugin {
    return VolumeKeysPlugin()
}
