import Foundation
import UserNotifications

// One line of the pipe (shared/node/banner.ts). `id` is a place: a new notification there replaces the one before, and
// `remove` takes it away. An older server sends only the four texts.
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
    return UNNotificationCategory(identifier: name, actions: buttons.map(\.action), intentIdentifiers: [], options: [])
  }
}

func shown(_ c: UNNotificationContent) -> UNNotificationPresentationOptions {
  c.interruptionLevel == .passive ? .list : c.sound == nil ? [.banner, .list] : [.banner, .list, .sound]
}

// The body of POST /api/waiting/answer for a press; nil for a notification without a place, which only opens Mekk.
func pressed(_ info: [AnyHashable: Any], action: String, text: String?) -> [String: String]? {
  guard let place = info["place"] as? String else { return nil }
  let button = action == UNNotificationDefaultActionIdentifier ? "open" : action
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
