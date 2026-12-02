import SwiftUI

/// One lifecycle/review indicator, independent comments and local work.
struct PullRequestIndicators: View {
    let status: PullRequestStatusData
    var body: some View {
        if status.hasIndicators, let pr = status.pullRequest {
            HStack(spacing: 9) {
                ReviewStatusIcon(state: pr.state, review: pr.review)
                if pr.newComments == true {
                    Image(systemName: "ellipsis.bubble").foregroundStyle(rgb(0x89cfff))
                        .help("Comments since the last push or rebase")
                        .accessibilityLabel("New comments")
                }
                if pr.localChanges == true {
                    if let diff = pr.localDiff {
                        if diff.added > 0 || diff.removed > 0 {
                            Text("+\(diff.added)").foregroundStyle(green)
                            Text("−\(diff.removed)").foregroundStyle(Color.red)
                        } else {
                            Text("Local changes").foregroundStyle(dim)
                        }
                    } else {
                        Text("Local changes").foregroundStyle(dim)
                    }
                }
                if let error = status.error ?? status.localError {
                    Image(systemName: "exclamationmark.triangle").foregroundStyle(amber).help(error)
                }
            }.font(.system(size: 11)).monospacedDigit().frame(minHeight: 14)
        }
    }
}

struct ReviewStatusIcon: View {
    let state: String?
    let review: String?
    @Environment(\.colorScheme) private var scheme
    private var kind: String {
        state == "merged" || state == "closed" ? state! : review ?? "unknown"
    }
    private var label: String {
        switch kind {
        case "merged": return "Merged"
        case "closed": return "Closed"
        case "approved": return "Approved"
        case "changes": return "Changes requested"
        case "waiting": return "Waiting for review"
        case "missing": return "Changes pushed without requesting review"
        default: return "Review unknown"
        }
    }
    private var color: Color {
        switch kind {
        case "merged": return scheme == .dark ? rgb(0xa371f7) : rgb(0x8250df)
        case "closed", "changes": return scheme == .dark ? rgb(0xf85149) : rgb(0xd1242f)
        case "approved": return scheme == .dark ? rgb(0x3fb950) : rgb(0x1a7f37)
        default: return scheme == .dark ? rgb(0xd29922) : rgb(0x9a6700)
        }
    }
    var body: some View {
        Group {
            switch kind {
            case "waiting":
                Circle().fill(color).frame(width: 5, height: 5).frame(width: 14, height: 14)
            case "approved": Image(systemName: "checkmark").font(.system(size: 13))
            case "merged", "closed", "changes":
                ReviewGlyph(kind: kind).stroke(
                    color, style: StrokeStyle(lineWidth: 1.4, lineCap: .round, lineJoin: .round)
                ).frame(width: 14, height: 14)
            case "missing": Image(systemName: "exclamationmark.circle").font(.system(size: 13))
            default: EmptyView()
            }
        }.foregroundStyle(color).help(label).accessibilityLabel(label)
    }
}

/// GitHub-style branch/merge/closed and file-diff silhouettes on a 16-point grid.
private struct ReviewGlyph: Shape {
    let kind: String
    func path(in rect: CGRect) -> Path {
        var p = Path()
        func line(_ points: [CGPoint]) {
            guard let first = points.first else { return }
            p.move(to: first)
            for point in points.dropFirst() { p.addLine(to: point) }
        }
        func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x, y: y) }
        if kind == "changes" {
            p.addRoundedRect(
                in: CGRect(x: 3, y: 1, width: 10, height: 14),
                cornerSize: CGSize(width: 1, height: 1))
            line([point(6, 5), point(10, 5)])
            line([point(8, 3), point(8, 7)])
            line([point(6, 11), point(10, 11)])
        } else {
            for center in [point(4, 3), point(4, 13), point(12, kind == "merged" ? 8 : 13)] {
                p.addEllipse(in: CGRect(x: center.x - 1.5, y: center.y - 1.5, width: 3, height: 3))
            }
            line([point(4, 4.5), point(4, 11.5)])
            if kind == "merged" {
                p.move(to: point(5, 4))
                p.addQuadCurve(to: point(10.5, 8), control: point(6, 8))
            } else {
                line([point(12, 8), point(12, 11.5)])
                line([point(10, 1), point(14, 5)])
                line([point(14, 1), point(10, 5)])
            }
        }
        return p.applying(CGAffineTransform(scaleX: rect.width / 16, y: rect.height / 16))
    }
}
