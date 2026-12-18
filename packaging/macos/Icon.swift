// Build-time rendering of the six-key dashboard mark, including Retina sizes.
import AppKit

let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)

func color(_ hex: Int) -> NSColor {
    NSColor(srgbRed: CGFloat(hex >> 16) / 255, green: CGFloat((hex >> 8) & 255) / 255,
            blue: CGFloat(hex & 255) / 255, alpha: 1)
}

func tile(_ rect: NSRect, _ radius: CGFloat, _ top: Int, _ bottom: Int) {
    let shape = NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius)
    NSGradient(starting: color(top), ending: color(bottom))!.draw(in: shape, angle: -90)
}

for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = size * scale
        let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
            bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
            colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        let context = NSGraphicsContext(bitmapImageRep: bitmap)!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = context
        let factor = CGFloat(pixels) / 1024
        context.cgContext.scaleBy(x: factor, y: factor)
        let base = NSRect(x: 100, y: 100, width: 824, height: 824)
        NSGraphicsContext.saveGraphicsState()
        let shadow = NSShadow()
        shadow.shadowColor = NSColor.black.withAlphaComponent(0.36)
        shadow.shadowBlurRadius = 28 * factor
        shadow.shadowOffset = NSSize(width: 0, height: -18 * factor)
        shadow.set()
        color(0x111316).setFill()
        NSBezierPath(roundedRect: base, xRadius: 185, yRadius: 185).fill()
        NSGraphicsContext.restoreGraphicsState()
        tile(base, 185, 0x60646b, 0x151719)
        tile(base.insetBy(dx: 6, dy: 6), 179, 0x30343b, 0x0c0e12)
        for row in 0..<2 {
            for column in 0..<3 {
                let accent = row == 1 && column == 1
                let key = NSRect(x: 194 + 222 * column, y: 297 + 222 * row, width: 192, height: 192)
                tile(key.insetBy(dx: -7, dy: -7), 48, 0x08090b, 0x070809)
                tile(key, 42, accent ? 0xf6ff7b : 0x939ba8, accent ? 0x838710 : 0x30343b)
                let cap = NSRect(x: key.minX + 3, y: key.minY + 15, width: 186, height: 175)
                tile(cap, 39, accent ? 0xf4ff73 : 0x69717e, accent ? 0xe4f222 : 0x454b56)
            }
        }
        NSGraphicsContext.restoreGraphicsState()
        let name = "icon_\(size)x\(size)" + (scale == 2 ? "@2x" : "") + ".png"
        try bitmap.representation(using: .png, properties: [:])!.write(to: directory.appendingPathComponent(name))
    }
}
