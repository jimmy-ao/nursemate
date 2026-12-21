enum PhoneNumber {
    /// The international form the API expects, or nil if this isn't a phone number.
    /// Numbers typed the French way, such as 01 99 00 00 01, get the +33 prefix.
    static func international(_ input: String) -> String? {
        var number = input.filter { !$0.isWhitespace && !".-()".contains($0) }
        if number.hasPrefix("00") {
            number = "+" + number.dropFirst(2)
        } else if number.hasPrefix("0"), number.count == 10 {
            number = "+33" + number.dropFirst()
        }
        return number.wholeMatch(of: /\+[1-9][0-9]{6,14}/) == nil ? nil : number
    }
}
