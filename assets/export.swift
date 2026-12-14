import Cocoa
import WebKit

struct Job {
    let svgPath: String
    let pngPaths: [String]
    let width: Int
    let height: Int
}

let jobs = [
    Job(svgPath: "assets/banner.svg", pngPaths: ["assets/banner.png"], width: 1200, height: 320),
    Job(svgPath: "assets/banner-dark.svg", pngPaths: ["assets/banner-dark.png"], width: 1200, height: 320),
    Job(svgPath: "assets/logo.svg", pngPaths: ["assets/logo.png"], width: 1024, height: 1024),
    Job(svgPath: "assets/icon.svg", pngPaths: ["assets/icon.png", "tools/cmd/banelit/icon.png"], width: 512, height: 512),
]

class Exporter: NSObject, WKNavigationDelegate {
    var idx = 0
    var wv: WKWebView?
    var currentJob: Job?

    func runNext() {
        if idx >= jobs.count {
            exit(0)
        }
        let job = jobs[idx]
        idx += 1
        currentJob = job
        guard let svg = try? String(contentsOfFile: job.svgPath, encoding: .utf8) else {
            fputs("failed to read \(job.svgPath)\n", stderr)
            exit(1)
        }
        let cfg = WKWebViewConfiguration()
        let view = WKWebView(frame: NSRect(x: 0, y: 0, width: job.width, height: job.height), configuration: cfg)
        view.setValue(false, forKey: "drawsBackground")
        view.navigationDelegate = self
        wv = view
        view.loadHTMLString("<html><body style='margin:0;padding:0;background:transparent;overflow:hidden'>\(svg)</body></html>", baseURL: nil)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        guard let job = currentJob else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
            let sc = WKSnapshotConfiguration()
            sc.rect = NSRect(x: 0, y: 0, width: job.width, height: job.height)
            sc.snapshotWidth = NSNumber(value: job.width)
            webView.takeSnapshot(with: sc) { img, err in
                guard let img = img,
                      let tiff = img.tiffRepresentation,
                      let rep = NSBitmapImageRep(data: tiff),
                      let png = rep.representation(using: .png, properties: [:]) else {
                    fputs("snapshot failed for \(job.svgPath): \(String(describing: err))\n", stderr)
                    exit(1)
                }
                if !hasVisiblePixels(rep) {
                    fputs("exported PNG is blank/transparent for \(job.svgPath)\n", stderr)
                    exit(1)
                }
                for out in job.pngPaths {
                    try! png.write(to: URL(fileURLWithPath: out))
                    print("exported \(out) (\(job.width)x\(job.height))")
                }
                self.runNext()
            }
        }
    }
}

func hasVisiblePixels(_ rep: NSBitmapImageRep) -> Bool {
    guard let data = rep.bitmapData else { return false }
    let spp = rep.samplesPerPixel
    let total = rep.pixelsWide * rep.pixelsHigh
    if spp < 4 { return true }
    for i in stride(from: 0, to: total * spp, by: spp) {
        if data[i + 3] > 0 {
            return true
        }
    }
    return false
}

let app = NSApplication.shared
let exporter = Exporter()
exporter.runNext()
app.run()
