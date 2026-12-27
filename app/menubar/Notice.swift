import Foundation
import UserNotifications

// One line of the pipe (shared/node/banner.ts). `id` is a place: a new notification there replaces the one before, and
// `remove` takes it away. `clear` takes all of them away. An older server sends only the four texts.
struct NoticeButton: Decodable, Equatable {
  var id: String
  var label: String
  var reply: Bool?
  var open: Bool?

  // None brings Mekk to the front by itself: Open does that with the link of the notification.
  var action: UNNotificationAction {
    reply == true
      ? UNTextInputNotificationAction(identifier: id, title: label, options: [], textInputButtonTitle: "Send", textInputPlaceholder: "Your answer")
      : UNNotificationAction(identifier: id, title: label, options: [])
  }
}

struct NoticeLine: Decodable, Equatable {
  var id: String?
  var remove: String?
  var clear: Bool?
  var title: String?
  var subtitle: String?
  var body: String?
  var url: String?
  var silent: Bool?
  var pops: Bool?
  var row: String?
  var request: String?
  var buttons: [NoticeButton]?

  var content: UNMutableNotificationContent {
    let c = UNMutableNotificationContent()
    c.title = title ?? "Mekk"
    c.subtitle = subtitle ?? ""
    c.body = body ?? ""
    if silent != true { c.sound = UNNotificationSound(named: UNNotificationSoundName("Glass")) } else if pops != true { c.interruptionLevel = .passive }
    c.userInfo = ["url": url, "place": id, "row": row, "request": request].compactMapValues { $0 }
    if let category { c.categoryIdentifier = category.identifier }
    return c
  }

  // macOS knows buttons only by a category. The answers differ for each question, so each set of buttons is one.
  var category: UNNotificationCategory? {
    guard let buttons, !buttons.isEmpty else { return nil }
    let name = buttons.map { "\($0.id)=\($0.label)" }.joined(separator: "|")
    // Only the message of the morning wants to know that you cleared it.
    return UNNotificationCategory(identifier: name, actions: buttons.map(\.action), intentIdentifiers: [], options: id == "morning" ? .customDismissAction : [])
  }
}

func shown(_ c: UNNotificationContent) -> UNNotificationPresentationOptions {
  c.interruptionLevel == .passive ? .list : c.sound == nil ? [.banner, .list] : [.banner, .list, .sound]
}

// The body of POST /api/waiting/answer for a press; nil for a notification without a place, which only opens Mekk.
func pressed(_ info: [AnyHashable: Any], action: String, text: String?) -> [String: String]? {
  guard let place = info["place"] as? String else { return nil }
  let button = [UNNotificationDefaultActionIdentifier: "open", UNNotificationDismissActionIdentifier: "dismiss"][action] ?? action
  let body: [String: String?] = ["place": place, "row": info["row"] as? String, "request": info["request"] as? String, "button": button, "text": text]
  return body.compactMapValues { $0 }
}

// The whole lines so far. What is left of the last one stays in `buffer`, and a line that is no notification is left out.
func noticeLines(_ buffer: inout Data) -> [NoticeLine] {
  var all: [NoticeLine] = []
  while let i = buffer.firstIndex(of: 10) {
    if let n = try? JSONDecoder().decode(NoticeLine.self, from: Data(buffer[..<i])) { all.append(n) }
    buffer = Data(buffer[(i + 1)...])
  }
  return all
}

// A chat that waits, as GET /api/waiting/list has it.
struct WaitingChat: Decodable, Equatable {
  var title: String
  var text: String
  var url: String
}

let maxWaiting = 5

func waitingChats(_ data: Data?) -> [WaitingChat] {
  struct Answer: Decodable { var rows: [WaitingChat] }
  return data.flatMap { try? JSONDecoder().decode(Answer.self, from: $0) }?.rows ?? []
}

// The lines of the menu: up to five chats, then how many there are besides.
func waitingLines(_ all: [WaitingChat]) -> [WaitingChat] {
  let more = all.count - maxWaiting
  let rest = more > 0 ? [WaitingChat(title: "\(more) more", text: "", url: "http://localhost:7777/?view=chats")] : []
  return all.prefix(maxWaiting) + rest
}

// A menu is as wide as its longest line.
func menuText(_ s: String) -> String {
  let line = s.split(whereSeparator: \.isNewline).first.map(String.init) ?? ""
  return line.count > 60 ? line.prefix(59).trimmingCharacters(in: .whitespaces) + "…" : line
}
