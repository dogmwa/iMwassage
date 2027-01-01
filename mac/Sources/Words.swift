import Foundation

/// The app speaks French or English, like the Mac.
private let french = Locale.preferredLanguages.first?.hasPrefix("fr") ?? false
func say(_ fr: String, _ en: String) -> String { french ? fr : en }

func when(_ date: Date) -> String {
    let f = RelativeDateTimeFormatter()
    f.locale = Locale(identifier: french ? "fr" : "en")
    return Date().timeIntervalSince(date) < 60 ? say("à l’instant", "just now") : f.localizedString(for: date, relativeTo: Date())
}
