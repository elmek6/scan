# Sıkı (Qt ölçülü) diyalog biçimi — Scan+

PDF Touch+'ta uygulanan düzenin (`PDF Touch+/docs/kompakt-olcu.md`) Scan+'a uyarlaması
(2026-11-17). Amaç: arayüz kütüphanesinin uzun, bol boşluklu kontrolleri yerine ScanIt'in
(Qt/Fusion) sıkı diyalog görünümü. Kod: `crates/scanplus-app/src/widgets.rs` ve `look.rs`.

## Ölçüler (tek yerde: `widgets.rs` sabitleri)

| Öğe | Değer |
|---|---|
| Yazı | 14 px, Segoe UI (2026-12-23, kullanıcı kararı: PDF Touch+ ile aynı); cetvel rakamları 12 px |
| Metin kutusu / açılır liste / sayı kutusu yüksekliği | 26 px, 1 px kenar, iç sol boşluk 5 px |
| Düğme | 28 px yükseklik, en az 88 px genişlik, köşe 2 px |
| Onay kutusu karesi | 14 px; radyo dairesi 14 px |
| Açılır liste satırı | 26 px |
| Radyo satırı | 22 px |
| Satırlar arası | 4 px |
| Grup kutusu iç boşluğu | yanlar 8 px, alt 7 px; grup başlığı 25 px, normal ağırlık |
| Varsayılan düğme (OK, Print, Save) | mavi kenar + açık mavi zemin |

## Bileşenler

`widgets.rs`: `edit`, `spin` (iki küçük ok), `combo`, `check`, `choice` (radyo), `push` (düğme,
isteğe bağlı ikon), `slide`, `group`, `modal`. Bütün sayfalar bunları kullanır (2026-12-23'ten beri
sol ayar sütunu da).

## Dikkat

- Sonucu ölçerek doğrula: `headless.rs` ile PNG al ve bak; "gözle tahmin" yetmez.
