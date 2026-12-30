//! What the form validators say ([`crate::Validator`]), in the languages an app lists. Not in [`super::Text`]: that enum
//! is exhaustive and public, so within a line it cannot grow. They join it in the next line.

/// A validator's message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FormText {
    /// "Enter a value": a field left empty.
    Required,
    /// "Use at least {count} characters".
    TooShort,
    /// "Use at most {count} characters".
    TooLong,
    /// "Enter a valid email address".
    InvalidEmail,
    /// "The values do not match": a field that must repeat another.
    NoMatch,
}

/// A language without a row shows this one.
const ENGLISH: [&str; 5] = [
    "Enter a value",
    "Use at least {count} characters",
    "Use at most {count} characters",
    "Enter a valid email address",
    "The values do not match",
];

impl FormText {
    /// The text in the app's language, or in English.
    pub(crate) fn text(self) -> &'static str {
        let language = super::language();
        TABLES
            .iter()
            .find(|(tag, _)| *tag == language)
            .map_or(&ENGLISH, |(_, table)| table)[self as usize]
    }
}

/// One table per language, in the order of [`FormText`]'s variants.
const TABLES: &[(&str, [&str; 5])] = &[
    #[cfg(feature = "language-de")]
    (
        "de",
        [
            "Bitte ausfüllen",
            "Mindestlänge in Zeichen: {count}",
            "Höchstlänge in Zeichen: {count}",
            "Gib eine gültige E-Mail-Adresse ein",
            "Die Eingaben stimmen nicht überein",
        ],
    ),
    #[cfg(feature = "language-es")]
    (
        "es",
        [
            "Introduce un valor",
            "Mínimo de caracteres: {count}",
            "Máximo de caracteres: {count}",
            "Introduce una dirección de correo válida",
            "Los valores no coinciden",
        ],
    ),
    #[cfg(feature = "language-fa")]
    (
        "fa",
        [
            "مقداری وارد کنید",
            "حداقل تعداد نویسه: {count}",
            "حداکثر تعداد نویسه: {count}",
            "یک نشانی ایمیل معتبر وارد کنید",
            "مقادیر یکسان نیستند",
        ],
    ),
    #[cfg(feature = "language-fr")]
    (
        "fr",
        [
            "Saisissez une valeur",
            "Nombre minimal de caractères : {count}",
            "Nombre maximal de caractères : {count}",
            "Saisissez une adresse e-mail valide",
            "Les valeurs ne correspondent pas",
        ],
    ),
    #[cfg(feature = "language-hi")]
    (
        "hi",
        [
            "कोई मान दर्ज करें",
            "कम से कम वर्ण: {count}",
            "अधिकतम वर्ण: {count}",
            "मान्य ईमेल पता दर्ज करें",
            "मान मेल नहीं खाते",
        ],
    ),
    #[cfg(feature = "language-id")]
    (
        "id",
        [
            "Masukkan nilai",
            "Jumlah karakter minimal: {count}",
            "Jumlah karakter maksimal: {count}",
            "Masukkan alamat email yang valid",
            "Nilai tidak cocok",
        ],
    ),
    #[cfg(feature = "language-it")]
    (
        "it",
        [
            "Inserisci un valore",
            "Numero minimo di caratteri: {count}",
            "Numero massimo di caratteri: {count}",
            "Inserisci un indirizzo email valido",
            "I valori non corrispondono",
        ],
    ),
    #[cfg(feature = "language-ja")]
    (
        "ja",
        [
            "値を入力してください",
            "最小文字数: {count}",
            "最大文字数: {count}",
            "有効なメールアドレスを入力してください",
            "値が一致しません",
        ],
    ),
    #[cfg(feature = "language-ko")]
    (
        "ko",
        [
            "값을 입력하세요",
            "최소 글자 수: {count}",
            "최대 글자 수: {count}",
            "올바른 이메일 주소를 입력하세요",
            "값이 일치하지 않습니다",
        ],
    ),
    #[cfg(feature = "language-nl")]
    (
        "nl",
        [
            "Vul een waarde in",
            "Minimaal aantal tekens: {count}",
            "Maximaal aantal tekens: {count}",
            "Vul een geldig e-mailadres in",
            "De waarden komen niet overeen",
        ],
    ),
    #[cfg(feature = "language-pl")]
    (
        "pl",
        [
            "Wpisz wartość",
            "Minimalna liczba znaków: {count}",
            "Maksymalna liczba znaków: {count}",
            "Wpisz prawidłowy adres e-mail",
            "Wartości nie są zgodne",
        ],
    ),
    #[cfg(feature = "language-pt")]
    (
        "pt",
        [
            "Introduza um valor",
            "Mínimo de caracteres: {count}",
            "Máximo de caracteres: {count}",
            "Introduza um endereço de e-mail válido",
            "Os valores não coincidem",
        ],
    ),
    #[cfg(feature = "language-ru")]
    (
        "ru",
        [
            "Введите значение",
            "Минимальное число символов: {count}",
            "Максимальное число символов: {count}",
            "Введите действительный адрес эл. почты",
            "Значения не совпадают",
        ],
    ),
    #[cfg(feature = "language-sv")]
    (
        "sv",
        [
            "Ange ett värde",
            "Minsta antal tecken: {count}",
            "Högsta antal tecken: {count}",
            "Ange en giltig e-postadress",
            "Värdena matchar inte",
        ],
    ),
    #[cfg(feature = "language-th")]
    (
        "th",
        [
            "กรอกค่า",
            "จำนวนอักขระขั้นต่ำ: {count}",
            "จำนวนอักขระสูงสุด: {count}",
            "กรอกที่อยู่อีเมลที่ถูกต้อง",
            "ค่าไม่ตรงกัน",
        ],
    ),
    #[cfg(feature = "language-tr")]
    (
        "tr",
        [
            "Bir değer girin",
            "En az karakter sayısı: {count}",
            "En fazla karakter sayısı: {count}",
            "Geçerli bir e-posta adresi girin",
            "Değerler eşleşmiyor",
        ],
    ),
    #[cfg(feature = "language-vi")]
    (
        "vi",
        [
            "Nhập một giá trị",
            "Số ký tự tối thiểu: {count}",
            "Số ký tự tối đa: {count}",
            "Nhập địa chỉ email hợp lệ",
            "Các giá trị không khớp",
        ],
    ),
    #[cfg(feature = "language-zh")]
    (
        "zh",
        [
            "请输入内容",
            "最少字符数：{count}",
            "最多字符数：{count}",
            "请输入有效的邮箱地址",
            "两次输入不一致",
        ],
    ),
];
