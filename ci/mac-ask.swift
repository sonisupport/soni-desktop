// The questions of macOS on the screen, for ci/try-mac.sh.
//   list             every window on the screen with its program, and the program in front
//   read             the questions: program, text and buttons
//   press <name>...  presses the first button of a question that has one of these names
//   settings <name>  the state of the switch of this app in the open page of the System Settings
import AppKit
import ApplicationServices
import Vision

let askers = ["universalAccessAuthWarn", "UserNotificationCenter", "SecurityAgent", "coreautha", "CoreServicesUIAgent"]

func windows() -> [[String: Any]] {
    CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
}

func get(_ e: AXUIElement, _ name: String) -> AnyObject? {
    var v: AnyObject?
    return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil
}

func words(_ e: AXUIElement) -> String {
    for name in [kAXTitleAttribute, kAXValueAttribute, kAXDescriptionAttribute] {
        if let s = get(e, name) as? String, !s.isEmpty { return s }
    }
    return ""
}

// Stops as soon as the visitor returns true.
@discardableResult
func walk(_ e: AXUIElement, _ depth: Int = 0, _ visit: (AXUIElement, String) -> Bool) -> Bool {
    if visit(e, get(e, kAXRoleAttribute) as? String ?? "?") { return true }
    if depth > 25 { return false }
    for c in get(e, kAXChildrenAttribute) as? [AXUIElement] ?? [] where walk(c, depth + 1, visit) { return true }
    return false
}

func line(_ w: [String: Any]) -> String {
    let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let n = { (k: String) in (b[k] as? NSNumber)?.intValue ?? 0 }
    return "\(w[kCGWindowOwnerName as String] ?? "?") layer \(w[kCGWindowLayer as String] ?? "?") at \(n("X")),\(n("Y")) size \(n("Width"))x\(n("Height")) \"\(w[kCGWindowName as String] ?? "")\""
}

// Everything a person can see or press in the windows of a program.
func tree(_ pid: pid_t) {
    walk(AXUIElementCreateApplication(pid)) { e, role in
        let id = get(e, "AXIdentifier") as? String ?? "", sub = get(e, kAXSubroleAttribute) as? String ?? ""
        if [kAXMenuBarRole, kAXMenuBarItemRole, kAXMenuRole, kAXMenuItemRole].contains(role) { return false }
        let name = words(e); if name.isEmpty && id.isEmpty && ![kAXWindowRole, kAXSheetRole, kAXTextFieldRole].contains(role) { return false }
        print("    \(role) \(sub) \"\(name.prefix(110))\" id=\(id.prefix(70)) value=\(String(describing: get(e, kAXValueAttribute) ?? "-" as AnyObject).prefix(40))")
        return false
    }
}

func pids(of name: String) -> [pid_t] {
    var found = NSWorkspace.shared.runningApplications.filter { $0.bundleIdentifier == name || $0.localizedName == name }.map { $0.processIdentifier }
    for w in windows() where w[kCGWindowOwnerName as String] as? String == name { if let p = w[kCGWindowOwnerPID as String] as? pid_t, !found.contains(p) { found.append(p) } }
    return found
}

func type(_ text: String) {
    for c in text {
        var u = Array(String(c).utf16)
        for down in [true, false] {
            let e = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: down)
            e?.keyboardSetUnicodeString(stringLength: u.count, unicodeString: &u); e?.post(tap: .cghidEventTap); usleep(8000)
        }
    }
}

let args = Array(CommandLine.arguments.dropFirst())
switch args.first ?? "read" {
case "list":
    print("front: \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "nobody")")
    for w in windows() where (w[kCGWindowLayer as String] as? Int ?? 0) < 25 || askers.contains(w[kCGWindowOwnerName as String] as? String ?? "") { print("  " + line(w)) }
case "settings":
    let name = args.dropFirst().first ?? ""
    for app in NSWorkspace.shared.runningApplications where app.bundleIdentifier == "com.apple.systempreferences" {
        walk(AXUIElementCreateApplication(app.processIdentifier)) { e, role in
            if role == kAXCheckBoxRole || role == "AXSwitch" || (role == kAXStaticTextRole && words(e).contains(name)) { print("  \(role) \(words(e)) \(get(e, kAXValueAttribute) ?? "" as AnyObject)") }
            return false
        }
    }
case "tree":
    for p in pids(of: args[1]) { print("  \(args[1]) \(p)"); tree(p) }
case "flip":
    // The switch of a program in the open page of the System Settings.
    for p in pids(of: "com.apple.systempreferences") {
        if walk(AXUIElementCreateApplication(p), 0, { e, role in
            guard role == kAXCheckBoxRole || role == "AXSwitch" else { return false }
            let all = words(e) + " " + (get(e, "AXIdentifier") as? String ?? "") + " " + (get(e, kAXDescriptionAttribute) as? String ?? "") + " " + (get(e, kAXTitleAttribute) as? String ?? "")
            guard all.contains(args[1]) else { return false }
            print("switch \(all) before \(get(e, kAXValueAttribute) ?? "-" as AnyObject): \(AXUIElementPerformAction(e, kAXPressAction as CFString).rawValue)")
            return true
        }) { exit(0) }
    }
    print("no switch"); exit(1)
case "push":
    // push <program> <button>...
    for p in pids(of: args[1]) {
        if walk(AXUIElementCreateApplication(p), 0, { e, role in
            guard role == kAXButtonRole, args.dropFirst(2).contains(words(e)) else { return false }
            print("\(args[1]): \(words(e)) \(AXUIElementPerformAction(e, kAXPressAction as CFString).rawValue)"); return true
        }) { exit(0) }
    }
    print("no button"); exit(1)
case "window":
    // The number of the largest normal window of a program, for screencapture -l.
    let mine = windows().filter { $0[kCGWindowOwnerName as String] as? String == args[1] && $0[kCGWindowLayer as String] as? Int == 0 }
    let area = { (w: [String: Any]) -> Double in
        let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
        return ((b["Width"] as? NSNumber)?.doubleValue ?? 0) * ((b["Height"] as? NSNumber)?.doubleValue ?? 0)
    }
    guard let w = mine.max(by: { area($0) < area($1) }), let n = w[kCGWindowNumber as String] as? Int else { exit(1) }
    print(n)
case "words":
    // The words in a picture, line by line.
    guard let image = NSImage(contentsOfFile: args[1])?.cgImage(forProposedRect: nil, context: nil, hints: nil) else { print("no picture"); exit(1) }
    let ask = VNRecognizeTextRequest(); ask.recognitionLevel = .accurate; ask.usesLanguageCorrection = false
    try? VNImageRequestHandler(cgImage: image).perform([ask])
    var rows: [(y: Double, parts: [(x: Double, text: String)])] = []
    for r in ask.results ?? [] {
        guard let text = r.topCandidates(1).first?.string else { continue }
        let y = Double(r.boundingBox.midY), x = Double(r.boundingBox.minX)
        if let i = rows.firstIndex(where: { abs($0.y - y) < 0.012 }) { rows[i].parts.append((x, text)) } else { rows.append((y, [(x, text)])) }
    }
    for row in rows.sorted(by: { $0.y > $1.y }) { print("  " + row.parts.sorted { $0.x < $1.x }.map { $0.text }.joined(separator: " | ")) }
case "login":
    // login <program> <user> <password>: an administrator answers the question for a password
    for p in pids(of: args[1]) {
        var user: AXUIElement?, secret: AXUIElement?
        walk(AXUIElementCreateApplication(p)) { e, role in
            guard role == kAXTextFieldRole else { return false }
            let sub = get(e, kAXSubroleAttribute) as? String
            if sub == kAXSecureTextFieldSubrole { secret = e; return true }
            if sub != "AXSearchField" { user = e }
            return false
        }
        guard let field = secret else { continue }
        var said = "\(args[1]):"
        if let u = user { said += " user \(AXUIElementSetAttributeValue(u, kAXValueAttribute as CFString, args[2] as CFTypeRef).rawValue) \"\(get(u, kAXValueAttribute) as? String ?? "")\"" }
        said += " password \(AXUIElementSetAttributeValue(field, kAXValueAttribute as CFString, args[3] as CFTypeRef).rawValue), \((get(field, kAXValueAttribute) as? String ?? "").count) characters"
        print(said); exit(0)
    }
    print("no password field"); exit(1)
case "password":
    // password <program> <text>: into the password field of a question
    for p in pids(of: args[1]) {
        if walk(AXUIElementCreateApplication(p), 0, { e, role in
            guard role == kAXTextFieldRole, get(e, kAXSubroleAttribute) as? String == kAXSecureTextFieldSubrole else { return false }
            let set = AXUIElementSetAttributeValue(e, kAXValueAttribute as CFString, args[2] as CFTypeRef).rawValue
            AXUIElementSetAttributeValue(e, kAXFocusedAttribute as CFString, kCFBooleanTrue)
            let there = (get(e, kAXValueAttribute) as? String ?? "").count
            print("password field: set \(set), \(there) characters")
            if there == 0 { usleep(300000); type(args[2]); print("typed, \((get(e, kAXValueAttribute) as? String ?? "").count) characters") }
            return true
        }) { exit(0) }
    }
    print("no password field"); exit(1)
default:
    let pids = Set(windows().filter { askers.contains($0[kCGWindowOwnerName as String] as? String ?? "") }.compactMap { $0[kCGWindowOwnerPID as String] as? pid_t })
    for pid in pids.sorted() {
        let app = AXUIElementCreateApplication(pid)
        let who = NSRunningApplication(processIdentifier: pid)?.localizedName ?? "\(pid)"
        var text: [String] = [], buttons: [String] = []
        let done = walk(app) { e, role in
            let name = words(e)
            if role == kAXStaticTextRole { text.append(name) }
            if role == kAXButtonRole {
                if args.count > 1, args.dropFirst().contains(name) {
                    print("\(who): \(name) \(AXUIElementPerformAction(e, kAXPressAction as CFString) == .success ? "pressed" : "refused")")
                    return true
                }
                buttons.append(name)
            }
            return false
        }
        if done { exit(0) }
        if args.first != "press" { print("\(who): \(text.joined(separator: " ")) [\(buttons.joined(separator: ", "))]") }
    }
    if args.first == "press" { print("nothing"); exit(1) }
}
