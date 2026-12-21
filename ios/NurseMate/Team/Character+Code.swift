/// Practice codes use only ASCII letters and digits; anything else the nurse
/// types, such as spaces or dashes, is ignored.
extension Character {
    var isASCIIAlphanumeric: Bool { isASCII && (isLetter || isNumber) }
}
