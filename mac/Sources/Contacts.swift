import Contacts
import Foundation

enum People {
    struct Person: Codable {
        let id, name: String
        let phones, emails: [String]
        let birthday, photo: String?
    }

    static var status: CNAuthorizationStatus { CNContactStore.authorizationStatus(for: .contacts) }
    static var allowed: Bool { status == .authorized }

    static func ask() async -> Bool { (try? await CNContactStore().requestAccess(for: .contacts)) ?? false }

    /// The whole address book: names, numbers, e-mails, birthdays and small photos. Notes and addresses stay here.
    static func all() throws -> [Person] {
        let keys: [CNKeyDescriptor] = [
            CNContactFormatter.descriptorForRequiredKeys(for: .fullName), CNContactOrganizationNameKey as CNKeyDescriptor, CNContactPhoneNumbersKey as CNKeyDescriptor,
            CNContactEmailAddressesKey as CNKeyDescriptor, CNContactBirthdayKey as CNKeyDescriptor, CNContactThumbnailImageDataKey as CNKeyDescriptor,
        ]
        var out: [Person] = []
        try CNContactStore().enumerateContacts(with: CNContactFetchRequest(keysToFetch: keys)) { c, _ in
            let name = CNContactFormatter.string(from: c, style: .fullName) ?? c.organizationName
            guard !name.isEmpty else { return }
            let day = c.birthday.flatMap { b in b.month.flatMap { m in b.day.map { String(format: "%04d-%02d-%02d", b.year ?? 2000, m, $0) } } }
            out.append(Person(
                id: c.identifier, name: name, phones: c.phoneNumbers.map(\.value.stringValue), emails: c.emailAddresses.map { $0.value as String }, birthday: day,
                photo: c.thumbnailImageData.flatMap { Preview.jpeg($0, side: 320) }?.base64EncodedString()))
        }
        return out.sorted { $0.id < $1.id }
    }
}
