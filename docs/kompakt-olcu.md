# Sıkı (Qt ölçülü) diyalog biçimi — Scan+

PDF Touch+'ta uygulanan düzenin (`PDF Touch+/docs/kompakt-olcu.md`) Scan+'a uyarlaması
(2026-11-17). Amaç: Slint Fluent stilinin uzun, bol boşluklu kontrolleri yerine ScanIt'in
(Qt/Fusion) sıkı diyalog görünümü. Kod: `crates/scanplus-app/ui/main.slint`.

## Ölçüler (tek yerde: `global Compact`)

| Öğe | Değer |
|---|---|
| Yazı | 12 px |
| Metin kutusu / açılır liste / sayı kutusu yüksekliği | 23 px, 1 px kenar, iç sol boşluk 5 px |
| Düğme | 25 px yükseklik, en az 88 px genişlik, köşe 2 px |
| Onay kutusu karesi | 13 px; radyo dairesi 14 px |
| Açılır liste satırı | 21 px |
| Radyo satırı | 22 px |
| Satırlar arası | 4 px |
| Grup kutusu iç boşluğu | yanlar 8 px, alt 7 px; grup başlığı 22 px, normal ağırlık |
| Varsayılan düğme (OK, Print, Save) | mavi kenar + açık mavi zemin |

## Bileşenler

Fluent'in `LineEdit`, `ComboBox`, `CheckBox`, `SpinBox`, `Button`'u kendi yazı boyutunu ve
yüksekliğini dayatır; dışarıdan küçültülemez. Bu yüzden beş küçük bileşen: `CompactEdit`,
`CompactSpin` (iki küçük ok), `CompactCombo`, `CompactCheck`, `CompactButton` (isteğe bağlı
`icon`). Renkler `Colors` globalinden (`input`, `menu`, `button-edge`, `hover-edge`...).

## Nerede kullanılır

Sayı sorusu, File > Settings, File > Print, Save sayfası (içindeki sekme çubuğu hariç).
Ana pencerenin sol ayar sütunu ve kart düğmeleri ScanIt'in kendi ölçüsünde bilinçli
tasarım olarak olduğu gibi kaldı (hâlâ Fluent kontrolleri).

## Dikkat

- Diyalog yüksekliği `box.preferred-height` olmalı; fazladan boşluk bölümlere dağılır.
- Sonucu ölçerek doğrula: başsız çizimle (MinimalSoftwareWindow + `draw_if_needed`) PNG al,
  diyalog renginin (#f0f0f0) sınır kutusunu say; "gözle" yetmez.
- Ölçü (2026-11-17, 1280x860 pencere, kenarlıksız iç kutu): sayı 358x142 -> 358x126,
  Settings 468x400 -> 468x366, Print 798x644 -> 798x632, Save paneli 354 -> 345 px yüksek.
