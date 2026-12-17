import Foundation

struct Search {
    static func normalize(_ text: String) -> String {
        text.folding(options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], locale: .current)
    }

    static func rank(_ names: [String], query: String) -> [Int] {
        let words = normalize(query).split(whereSeparator: { $0.isWhitespace }).map(String.init)
        if words.isEmpty { return Array(names.indices) }
        var hits = [(Int, Int)]()
        for (index, name) in names.enumerated() {
            let s = normalize(name)
            var score = 0
            for word in words {
                if let r = s.range(of: word) {
                    score += r.lowerBound == s.startIndex ? 100 : (s[s.index(before: r.lowerBound)].isLetter ? 60 : 85)
                } else {
                    var rest = s[...]
                    for c in word {
                        guard let i = rest.firstIndex(of: c) else { score = -100000; break }
                        rest = rest[rest.index(after: i)...]
                    }
                    if score < 0 { break }
                    score += 10
                }
            }
            if score >= 0 { hits.append((index, score)) }
        }
        return hits.sorted { $0.1 == $1.1 ? $0.0 < $1.0 : $0.1 > $1.1 }.map { $0.0 }
    }
}

struct Session {
    var active = false
    var query = ""
    var selection = 0
    var cancelled = false
    mutating func flags(_ held: Bool) -> Bool {
        if !held { cancelled = false }
        guard held != active, !cancelled else { return false }
        active = held
        if held { query = ""; selection = 0 }
        return true
    }
    mutating func cancel() { active = false; cancelled = true }
    mutating func move(_ step: Int, count: Int) {
        selection = count == 0 ? 0 : (selection + step + count) % count
    }
}
