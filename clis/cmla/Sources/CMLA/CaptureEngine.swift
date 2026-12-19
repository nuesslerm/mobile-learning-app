import AppKit
import CoreGraphics
import Foundation
import ScreenCaptureKit
import Vision

struct ScreenCapture {
    let image: CGImage
    let displayID: CGDirectDisplayID
    let pixelWidth: Int
    let pixelHeight: Int
    let capturedAt: Date
}

enum CaptureError: LocalizedError {
    case noDisplay
    case emptyOCR

    var errorDescription: String? {
        switch self {
        case .noDisplay: return "No display available to capture"
        case .emptyOCR: return "No text was recognized"
        }
    }
}

enum CaptureEngine {
    static func screenRecordingGranted() -> Bool {
        CGPreflightScreenCaptureAccess()
    }

    @discardableResult
    static func requestScreenRecording() -> Bool {
        CGRequestScreenCaptureAccess()
    }

    /// One-shot in-process ScreenCaptureKit capture of the main display; pixels stay in memory.
    static func captureMainDisplay() async throws -> ScreenCapture {
        let mainID = CGMainDisplayID()
        let pixelWidth = CGDisplayPixelsWide(mainID)
        let pixelHeight = CGDisplayPixelsHigh(mainID)
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
        let display = content.displays.first(where: { $0.displayID == mainID }) ?? content.displays.first
        guard let display else { throw CaptureError.noDisplay }
        let filter = SCContentFilter(display: display, excludingWindows: [])
        let config = SCStreamConfiguration()
        config.width = pixelWidth
        config.height = pixelHeight
        config.showsCursor = false
        config.captureResolution = .best
        config.scalesToFit = false
        let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config)
        return ScreenCapture(
            image: image,
            displayID: display.displayID,
            pixelWidth: image.width,
            pixelHeight: image.height,
            capturedAt: Date()
        )
    }

    /// Local Apple Vision text recognition, top-to-bottom in reading order.
    static func recognizeText(in image: CGImage) throws -> [String] {
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        request.usesLanguageCorrection = true
        request.recognitionLanguages = ["en-US"]
        let handler = VNImageRequestHandler(cgImage: image, options: [:])
        try handler.perform([request])
        let observations = request.results ?? []
        let ordered = observations.sorted { left, right in
            let a = left.boundingBox
            let b = right.boundingBox
            if abs(a.midY - b.midY) > 0.012 { return a.midY > b.midY }
            return a.minX < b.minX
        }
        return ordered.compactMap { $0.topCandidates(1).first?.string }
    }
}
