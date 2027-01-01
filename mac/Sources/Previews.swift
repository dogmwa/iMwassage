import AVFoundation
import Foundation
import ImageIO
import UniformTypeIdentifiers

/// Browsers cannot read everything a Mac can: each file leaves with what the page needs to show it.
struct Preview {
    var data: Data?
    var type = ""
    /// Type of the original, when the database does not know it.
    var original: String?
    var headers: [String: String] = [:]

    static func make(for file: URL, mime: String?) async -> Preview {
        if mime?.hasPrefix("video/") == true { return await video(file) }
        if mime?.hasPrefix("audio/") == true { return await audio(file) }
        return image(file) ?? Preview()
    }

    private static func encode(_ image: CGImage, alpha: Bool) -> Data? {
        let out = NSMutableData(), type = alpha ? UTType.png : UTType.jpeg
        guard let d = CGImageDestinationCreateWithData(out, type.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(d, image, [kCGImageDestinationLossyCompressionQuality: 0.82] as CFDictionary)
        return CGImageDestinationFinalize(d) ? out as Data : nil
    }

    static func shrink(_ source: CGImageSource, to side: Int) -> CGImage? {
        CGImageSourceCreateThumbnailAtIndex(source, 0, [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: side,
        ] as CFDictionary)
    }

    static func jpeg(_ data: Data, side: Int) -> Data? {
        CGImageSourceCreateWithData(data as CFData, nil).flatMap { shrink($0, to: side) }.flatMap { encode($0, alpha: false) }
    }

    private static func image(_ file: URL) -> Preview? {
        guard let s = CGImageSourceCreateWithURL(file as CFURL, nil), CGImageSourceGetCount(s) > 0, let type = CGImageSourceGetType(s).flatMap({ UTType($0 as String) }),
            type.conforms(to: .image), let small = shrink(s, to: 1600)
        else { return nil }
        var p = Preview()
        p.original = type.preferredMIMEType
        p.headers = ["X-Width": "\(small.width)", "X-Height": "\(small.height)"]
        let size = (try? file.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0
        let readable = [UTType.jpeg, .png, .gif, .webP].contains { type.conforms(to: $0) }
        // animated pictures and light ones are shown as they are
        if readable && (type.conforms(to: .gif) || size < 500_000) { return p }
        let alpha = ![.none, .noneSkipFirst, .noneSkipLast].contains(small.alphaInfo)
        p.data = encode(small, alpha: alpha)
        p.type = alpha ? "image/png" : "image/jpeg"
        return p
    }

    private static func video(_ file: URL) async -> Preview {
        var p = Preview()
        let asset = AVURLAsset(url: file)
        if let d = try? await asset.load(.duration), d.isNumeric { p.headers["X-Seconds"] = String(format: "%.1f", d.seconds) }
        let g = AVAssetImageGenerator(asset: asset)
        g.appliesPreferredTrackTransform = true
        g.maximumSize = CGSize(width: 1600, height: 1600)
        if let shot = try? await g.image(at: .zero).image {
            p.headers["X-Width"] = "\(shot.width)"
            p.headers["X-Height"] = "\(shot.height)"
            p.data = encode(shot, alpha: false)
            p.type = "image/jpeg"
        }
        return p
    }

    /// Voice messages use a format only Safari knows. The copy is AAC, with the 35 bars of its waveform.
    private static func audio(_ file: URL) async -> Preview {
        var p = Preview()
        let out = Store.folder.appendingPathComponent(UUID().uuidString + ".m4a")
        defer { try? FileManager.default.removeItem(at: out) }
        let run = Process()
        run.executableURL = URL(fileURLWithPath: "/usr/bin/afconvert")
        run.arguments = ["-f", "m4af", "-d", "aac", file.path, out.path]
        run.standardError = FileHandle.nullDevice
        run.standardOutput = FileHandle.nullDevice
        guard (try? run.run()) != nil else { return p }
        run.waitUntilExit()
        guard run.terminationStatus == 0, let sound = try? AVAudioFile(forReading: out) else { return p }
        p.data = try? Data(contentsOf: out)
        p.type = "audio/mp4"
        p.headers["X-Seconds"] = String(format: "%.1f", Double(sound.length) / sound.processingFormat.sampleRate)
        p.headers["X-Bars"] = bars(sound).map(String.init).joined(separator: ",")
        return p
    }

    private static func bars(_ sound: AVAudioFile) -> [Int] {
        let n = 35, each = max(1, AVAudioFrameCount(sound.length) / AVAudioFrameCount(n))
        guard let buffer = AVAudioPCMBuffer(pcmFormat: sound.processingFormat, frameCapacity: each) else { return [] }
        var levels: [Float] = []
        for _ in 0..<n {
            guard (try? sound.read(into: buffer, frameCount: each)) != nil, let d = buffer.floatChannelData?[0], buffer.frameLength > 0 else { levels.append(0); continue }
            levels.append(sqrt((0..<Int(buffer.frameLength)).reduce(0) { $0 + d[$1] * d[$1] } / Float(buffer.frameLength)))
        }
        let top = max(levels.max() ?? 0, 0.001)
        return levels.map { 4 + Int(17 * sqrt($0 / top)) }
    }
}
