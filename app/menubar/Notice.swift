import Foundation
import UserNotifications

// One line of the pipe (shared/node/banner.ts). `id` is a place: a new notification there replaces the one before, and
// `remove` takes it away. An older server sends only the four texts.
struct NoticeLine: Decodable, Equatable {
  var id: String?
  var remove: String?
  var title: String?
  var subtitle: String?
  var body: String?
  var url: String?
  var silent: Bool?

  var content: UNMutableNotificationContent {
    let c = UNMutableNotificationContent()
    c.title = title ?? "Mekk"
    c.subtitle = subtitle ?? ""
    c.body = body ?? ""
    if silent == true { c.interruptionLevel = .passive } else { c.sound = UNNotificationSound(named: UNNotificationSoundName("Glass")) }
    if let url { c.userInfo = ["url": url] }
    return c
  }
}

func shown(_ c: UNNotificationContent) -> UNNotificationPresentationOptions {
  c.interruptionLevel == .passive ? .list : [.banner, .list, .sound]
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
