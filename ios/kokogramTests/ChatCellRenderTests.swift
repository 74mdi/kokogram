import XCTest
import UIKit
@testable import kokogram

/// Draws the real message cell, with the read marker set, to a PNG.
///
/// This is a render, not a capture from a device: the cell is the one the chat builds for every
/// message, laid out and drawn by UIKit here, and the PNG lands in the temporary directory for CI
/// to publish. The whole chat screen needs a signed-in core; the cell does not, so this is the cell.
final class ChatCellRenderTests: XCTestCase {
    func testYourOwnMessageReadByTheOtherPersonCarriesTheMarker() throws {
        let cell = MessageCell()
        let p = Theme.palette
        cell.backgroundColor = p.bg
        cell.author.text = "nadia  05:46"
        cell.author.textColor = p.ink2
        cell.body.text = "they did, thank you"
        cell.body.textColor = p.ink
        cell.read.textColor = p.ink3
        cell.showRead(true)

        let width: CGFloat = 390
        cell.bounds = CGRect(x: 0, y: 0, width: width, height: 200)
        cell.contentView.bounds = cell.bounds
        cell.setNeedsLayout()
        cell.layoutIfNeeded()
        let height = max(44, cell.contentView.systemLayoutSizeFitting(
            CGSize(width: width, height: UIView.layoutFittingCompressedSize.height),
            withHorizontalFittingPriority: .required, verticalFittingPriority: .fittingSizeLevel).height + 12)
        cell.bounds = CGRect(x: 0, y: 0, width: width, height: height)
        cell.contentView.bounds = cell.bounds
        cell.layoutIfNeeded()

        let renderer = UIGraphicsImageRenderer(bounds: cell.bounds)
        let image = renderer.image { ctx in cell.layer.render(in: ctx.cgContext) }
        let data = try XCTUnwrap(image.pngData(), "no PNG")
        let dir = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("renders")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let out = dir.appendingPathComponent("chat-read.png")
        try data.write(to: out)
        XCTAssertGreaterThan(data.count, 500, "the render was written but is empty")
        print("rendered \(out.path)")
    }

    /// The row a message waiting for someone's device is drawn as: "waiting" in the quiet colour with the reason under it,
    /// which is the state the desktop showed first and the phone had no picture of. The words come from `PendingRow`, so
    /// this draws the same sentence the app draws rather than a copy of it.
    func testAMessageWaitingForSomeoneIsDrawnWithTheReason() throws {
        let why = "this will go when alice opens Kokogram on a device"
        let cell = MessageCell()
        let p = Theme.palette
        cell.backgroundColor = p.bg
        cell.author.text = "me  05:52"
        cell.author.textColor = p.ink2
        cell.body.text = "waiting on 20261231"
        cell.body.textColor = p.ink2
        cell.showState(PendingRow.state(failed: false, waiting: why), color: p.ink3, wraps: true)

        let width: CGFloat = 390
        cell.bounds = CGRect(x: 0, y: 0, width: width, height: 200)
        cell.contentView.bounds = cell.bounds
        cell.setNeedsLayout()
        cell.layoutIfNeeded()
        let height = max(44, cell.contentView.systemLayoutSizeFitting(
            CGSize(width: width, height: UIView.layoutFittingCompressedSize.height),
            withHorizontalFittingPriority: .required, verticalFittingPriority: .fittingSizeLevel).height + 12)
        cell.bounds = CGRect(x: 0, y: 0, width: width, height: height)
        cell.contentView.bounds = cell.bounds
        cell.layoutIfNeeded()

        let renderer = UIGraphicsImageRenderer(bounds: cell.bounds)
        let image = renderer.image { ctx in cell.layer.render(in: ctx.cgContext) }
        let data = try XCTUnwrap(image.pngData(), "no PNG")
        let dir = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("renders")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let out = dir.appendingPathComponent("chat-waiting.png")
        try data.write(to: out)
        XCTAssertGreaterThan(data.count, 500, "the render was written but is empty")
        print("rendered \(out.path)")
    }
}
