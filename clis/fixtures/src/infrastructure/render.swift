import AppKit

let text = String(decoding: FileHandle.standardInput.readDataToEndOfFile(), as: UTF8.self)
let label = NSAttributedString(string: text, attributes: [
    .font: NSFont.monospacedSystemFont(ofSize: 28, weight: .regular),
    .foregroundColor: NSColor.black,
])
let options: NSString.DrawingOptions = [.usesLineFragmentOrigin, .usesFontLeading]
let limit = NSSize(width: 1184, height: 8192)
let bounds = label.boundingRect(with: limit, options: options)
guard bounds.height < limit.height else { exit(2) }
let height = max(240, Int(ceil(bounds.height)) + 96)
let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1280, pixelsHigh: height,
    bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
    bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
NSColor.white.setFill()
NSRect(x: 0, y: 0, width: 1280, height: height).fill()
label.draw(with: NSRect(x: 48, y: 48, width: 1184, height: height - 96), options: options)
NSGraphicsContext.current = nil
try bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
