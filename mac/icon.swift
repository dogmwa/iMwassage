// Draws the app icon: swift icon.swift <folder.iconset>
import AppKit

let folder = CommandLine.arguments[1]
func bubble(_ r: CGRect, tail right: Bool) -> CGPath {
    let p = CGMutablePath(), k = r.height
    let x = right ? r.maxX : r.minX, s: CGFloat = right ? -1 : 1
    p.move(to: CGPoint(x: x + s * k * 0.62, y: r.minY + k * 0.02))
    p.addCurve(to: CGPoint(x: x + s * k * 0.03, y: r.minY - k * 0.13), control1: CGPoint(x: x + s * k * 0.4, y: r.minY - k * 0.1), control2: CGPoint(x: x + s * k * 0.2, y: r.minY - k * 0.15))
    p.addCurve(to: CGPoint(x: x + s * k * 0.08, y: r.minY + k * 0.3), control1: CGPoint(x: x + s * k * 0.13, y: r.minY - k * 0.02), control2: CGPoint(x: x + s * k * 0.12, y: r.minY + k * 0.1))
    p.closeSubpath()
    return CGPath(roundedRect: r, cornerWidth: k * 0.46, cornerHeight: k * 0.46, transform: nil).union(p)
}
func draw(_ c: CGContext, _ n: CGFloat) {
    c.scaleBy(x: n / 1024, y: n / 1024)
    let space = CGColorSpace(name: CGColorSpace.sRGB)!, tile = CGRect(x: 100, y: 100, width: 824, height: 824)
    func rgb(_ h: Int, _ a: CGFloat = 1) -> CGColor { CGColor(colorSpace: space, components: [CGFloat(h >> 16) / 255, CGFloat(h >> 8 & 255) / 255, CGFloat(h & 255) / 255, a])! }
    let shape = CGPath(roundedRect: tile, cornerWidth: 186, cornerHeight: 186, transform: nil)
    c.saveGState()
    c.setShadow(offset: CGSize(width: 0, height: -10 * n / 1024), blur: 24 * n / 1024, color: rgb(0, 0.3))
    c.addPath(shape); c.setFillColor(rgb(0x1d1d22)); c.fillPath()
    c.restoreGState()
    c.saveGState()
    c.addPath(shape); c.clip()
    c.drawLinearGradient(CGGradient(colorsSpace: space, colors: [rgb(0x3b3b42), rgb(0x17171b)] as CFArray, locations: [0, 1])!, start: CGPoint(x: 0, y: 924), end: CGPoint(x: 0, y: 100), options: [])
    c.addPath(bubble(CGRect(x: 212, y: 546, width: 420, height: 196), tail: false)); c.setFillColor(rgb(0xffffff, 0.22)); c.fillPath()
    c.addPath(bubble(CGRect(x: 332, y: 290, width: 480, height: 196), tail: true)); c.clip()
    c.drawLinearGradient(CGGradient(colorsSpace: space, colors: [rgb(0x6ac8ff), rgb(0x0a84ff)] as CFArray, locations: [0, 1])!, start: CGPoint(x: 0, y: 486), end: CGPoint(x: 0, y: 260), options: [])
    c.restoreGState()
}
for (side, names) in [(16, ["16x16"]), (32, ["16x16@2x", "32x32"]), (64, ["32x32@2x"]), (128, ["128x128"]), (256, ["128x128@2x", "256x256"]), (512, ["256x256@2x", "512x512"]), (1024, ["512x512@2x"])] {
    let c = CGContext(data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    draw(c, CGFloat(side))
    let png = NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!
    for name in names { try! png.write(to: URL(fileURLWithPath: "\(folder)/icon_\(name).png")) }
}
