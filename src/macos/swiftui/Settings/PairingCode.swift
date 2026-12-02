import AppKit
import SwiftUI
import CoreImage.CIFilterBuiltins

struct QRPattern {
    let side: Int
    let modules: [Bool]
}

@MainActor final class PairingModel: ObservableObject {
    @Published var pattern: QRPattern?
    private var link = ""
    init(_ link: String) { load(link) }
    func load(_ value: String) {
        guard link != value else { return }
        link = value
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(value.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage,
            let image = CIContext().createCGImage(
                output, from: output.extent, format: .RGBA8,
                colorSpace: CGColorSpaceCreateDeviceRGB()), let data = image.dataProvider?.data,
            let bytes = CFDataGetBytePtr(data)
        else {
            pattern = nil
            return
        }
        let side = image.width
        pattern = QRPattern(
            side: side,
            modules: (0..<side * side).map {
                bytes[($0 / side) * image.bytesPerRow + ($0 % side) * 4] < 128
            })
    }
}

struct PairingCode: View {
    let link: String
    @StateObject private var model: PairingModel
    init(link: String) {
        self.link = link
        _model = StateObject(wrappedValue: PairingModel(link))
    }
    var body: some View {
        let pattern = model.pattern
        Canvas { context, size in
            guard let pattern else { return }
            let side = pattern.side
            let unit = floor(min(size.width, size.height) / CGFloat(side + 8))
            let inset = (size.width - unit * CGFloat(side)) / 2
            var path = Path()
            for y in 0..<side {
                for x in 0..<side where pattern.modules[y * side + x] {
                    path.addRect(
                        CGRect(
                            x: inset + CGFloat(x) * unit, y: inset + CGFloat(y) * unit, width: unit,
                            height: unit))
                }
            }
            context.fill(path, with: .color(.black), style: FillStyle(antialiased: false))
        }.frame(width: 200, height: 200).background(Color.white).clipShape(
            RoundedRectangle(cornerRadius: 10)
        )
        .overlay {
            if pattern == nil {
                Text("QR code unavailable").font(.system(size: 11)).foregroundStyle(Color.gray)
            }
        }
        .onChange(of: link) { model.load($0) }
    }
}
