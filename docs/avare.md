# Avare işler: yabancı (paralel) agent'lara verilen küçük işler

Bu dosya **ana oturumun yolunu kesmeyen** işleri tutar. Her iş tek başına anlaşılır, tek başına
doğrulanır ve tek bir commit'le kapanır. Arayüz (Slint, `scanplus-app`) buraya girmez.
Bir iş bitince satırı buradan silinir ve `ASAMALAR.md`'ye ana oturum tek satır yazar.

## Sana verilen iş

Kullanıcı sana bir iş numarası verdi (örn. "AV-2'yi yap"). Yalnızca o işi yap. Numara verilmediyse
listedeki ilk `Durum: boş` işi al. Bir oturumda **tek iş**.

## Kurallar (zorunlu; biri bozulursa iş geçersiz sayılır)

### Okuma
1. Önce `AGENTS.md`'yi (öncelikler, değişmezler, kod kuralları) sonra bu dosyayı oku. İşin Python
   karşılığını **baştan sona oku**; tahminle yazma.
2. Türkçe konuş; commit mesajı Türkçe; kod içi yorumlar ve arayüz metni basit İngilizce.

### Ana oturumla çakışmamak için
3. **İşi üstlendiğini önce commit et:** işinin satırında `Durum: boş` → `Durum: alındı (AV-n)`,
   yalnızca bu dosyayı commit et. Satır zaten `alındı` ise o işe girme.
4. **Yalnızca işin "Dokunulacak" listesindeki dosyalara dokun.** Başka bir dosyayı değiştirmen
   gerekiyorsa (örn. `Cargo.toml`, başka crate) **durma, işi bırak**: `Durum: boş`a çevir,
   "Takıldı" satırına iki cümle yaz, commit et.
5. Asla dokunma: `crates/scanplus-app/**` (arayüz), kök `Cargo.toml`, `Cargo.lock`, `Derle.bat`,
   `AGENTS.md`, `ASAMALAR.md`, `.gitignore`, `.claude/`, `assets/`, başka işin dosyaları.
   **Yeni bağımlılık ekleme** (L0 crate'leri hiçbir crate kullanamaz; katman testi düşer).
6. Aynı klasörde ana oturum da çalışıyor. Git'te:
   - `git add` ile **yalnızca kendi dosyalarını adıyla** ekle. `git add -A`, `git add .`,
     `git commit -a` **yasak**.
   - `git stash`, `git reset`, `git checkout -- <dosya>`, `git restore`, `git clean`, `git rebase`,
     dal değiştirme **yasak**. Başkasının değişikliğini geri alma, biçimlendirme.
   - Push yok, uzak depo yok.
7. Denetimleri **yalnızca kendi crate'in için** çalıştır (ana oturumun yarım işi seni bağlamaz):
   ```
   cargo fmt -p <crate> --check
   cargo clippy -p <crate> --all-targets -- -D warnings
   cargo clippy -p <crate> --lib -- -D warnings -D clippy::unwrap_used -D clippy::expect_used -D clippy::panic -D clippy::unreachable
   cargo test -p <crate>
   ```
   `cargo fmt` (düzeltme) da yalnızca `-p <crate>` ile. `cargo` PATH'te değilse:
   `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`. `Derle.bat`'ı çalıştırma (programı
   kapatıp açar, kullanıcının işini böler).

### Sınırlar
8. Proje klasörü dışına çıkma. Tek istisna Python sürümünü **okumak**:
   `C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src` (ve kopyalama için `..\PDF Touch+`'ı okumak).
   Python klasörüne **yazma**, orada `pytest` çalıştırma (önbellek yazar); Python kodunu
   karşılaştırma betiğinden `sys.path` ile içe aktarıp çağırmak serbest.
9. İnternetten bir şey indirme. Örnek veri gerekiyorsa **kodla üret**. Gerçek tarama görüntüsü
   kullanma, basma, kopyalama.

### Kod
10. `AGENTS.md`'nin kod kuralları: string anahtar yok (sabit küme → `enum`, çok değer → `struct`);
    üretim kodunda `unwrap/expect/panic!/unreachable!` ve girdiye bağlı dizi indeksi yok
    (`get()`, `?`, `Result`); her `pub` öğenin `///` belgesi var (`missing_docs`).
11. Python'la **aynı sonuç**: aynı adlar (Rust biçiminde), aynı sınır durumları, aynı yuvarlama.
    Bilerek farklı yaptığın her şeyi commit mesajına "Sapma:" diye yaz.
12. Python testlerinin karşılığı `crates/<crate>/tests/<ad>.rs`'e gelir; her Python testi için en
    az bir Rust testi, adı Python testinin adına benzer.
13. Karşılaştırma betiği istenen işlerde: `tools/karsilastir_<ad>.py` + Rust tarafı
    `crates/<crate>/examples/dump_<ad>.rs`. Betik aynı vakaları iki tarafa verip çıktıları satır
    satır karşılaştırır ve sonunda `FARK YOK` ya da farkları basar. Elle kopyalanmış beklenen
    değer karşılaştırma sayılmaz. Biçim `tools/README.md`'de.

### Bitirme
14. Bitmeden önce 7. maddedeki dört komut temiz ve (varsa) betik `FARK YOK` diyor.
15. Tek commit: `AV-<n>: <tek satır>` + gövde (ne yapıldı, sapmalar) + `Doğrulama:` satırı
    (komutlar ve sonuç). Aynı commit'te bu dosyadaki satırını `Durum: bitti` yap.
16. Takılırsan uydurma: işi `Durum: boş`a çevir, "Takıldı"ya iki satır yaz, commit et, dur.

## İşler

## Takıldı

(boş)
