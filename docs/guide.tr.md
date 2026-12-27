# Polyonga kılavuzu

[English](guide.md) · **Türkçe** · [README'ye dön](../README.tr.md)

## Pencere

- **Sol:** parçalar, şekiller, sahnedeki nesneler ve yapay zeka asistanı. Kenardaki simgeler aralarında geçiş yapar.
- **Orta:** 3D görünüm; üstünde araçlar, altında renkler.
- **Sağ:** seçili olanın ayarları.

Görünüm menüsündeki **Kontroller**, fareyi ve bütün tuşları gösterir.

| Tuş | |
|---|---|
| Q W E R B | Seç, taşı, döndür, ölçekle, boya |
| F | Seçime odaklan |
| 1, 3, 7 | Önden, sağdan ve üstten görünüm |
| 5 | Perspektifi aç veya kapat |
| Oklar, Page Up, Page Down | Bir ızgara adımı taşı |
| Tab | Nokta, kenar ve yüzeyleri düzenle |
| Ctrl + C, X, V, D | Kopyala, kes, yapıştır, çoğalt |
| Ctrl + G, Ctrl + Shift + G | Grupla, grubu dağıt |
| Delete | Sil |
| Esc | Bulunulan moddan çık veya seçimi bırak |

## Model kurma

Soldan bir parçaya veya şekle, sonra koymak istediğiniz yere tıklayın. Nesne, farenin altında ne varsa onun üstüne oturur. R döndürür, Shift + tık art arda koyar, Esc vazgeçer.

Nesneyi sürükleyerek zeminde kaydırın ya da aracın oklarını, halkalarını ve tutamaklarını çekin. Hareketler ızgaraya yapışır; bunu bir anlığına kapatmak için Ctrl'yi basılı tutun. Adımın boyu mıknatıs düğmesinin yanında ve ayarlardadır.

Tek tık bütün grubu, çift tık içindeki nesneyi seçer. Shift + tık ve kutu çizmek birden çok nesne seçer.

## Şekiller

Her şekil, silindirin kenar sayısı gibi ayarlarını korur. **Şekil çiz** bir çizim alanı açar: tıklayarak nokta ekleyin, sürükleyerek taşıyın, sağ tıkla silin. Çizginize sonra hacim verilir ya da bir eksen etrafında döndürülür.

**Değiştiriciler** şeklin ayarlarını bozmadan onu değiştirir ve yukarıdan aşağıya çalışır:

| Değiştirici | |
|---|---|
| Kenar yumuşat | Keskin kenarları keser veya yuvarlar |
| Aynala | Aynadaki kopyasını ekler |
| Tekrarla, Daire boyunca tekrarla | Sırayla veya bir eksenin etrafında kopyalar ekler |
| Sivrilt, Burk, Bük | Aşağıdan yukarıya biçim değiştirir |
| Düzensiz yap | El yapımı görünsün diye noktaları biraz oynatır |
| Böl | Her yüzeyi parçalara ayırır |

**Şekilleri birleştirmek** için önce değişecek olanı, sonra diğerlerini seçin; sağdan birleştirmeyi, kesip çıkarmayı ya da yalnızca kesişimi seçin. Diğerleri sahne listesinde ilkinin altına geçer ve değiştirilmeye devam edebilir.

## Serbest düzenleme

Tab, şekli serbest modele çevirir. Şeklin ayarları ve değiştiricileri o zaman sabitlenir; Geri al onları getirir. 1, 2 ve 3 ile nokta, kenar veya yüzey seçin ve sağdaki araçları kullanın. X yüzeyi çıkartır, I içe alır. Son adımın miktarı, araçların altından hâlâ değiştirilebilir. Halka kesmek için bir kenar seçili olmalıdır.

## Renkler

Görünümün altındaki renkler projeye aittir. Bir renge tıklamak seçimi boyar. Boya aracında tıklamak veya sürüklemek farenin altındakini boyar, Alt + tık renk alır. Kalem, bir rengi kullanıldığı her yerde değiştirir; metal, pürüz ve parlama da renge dahildir. Palet düğmesi bütün standart renkleri birden değiştirir.

## Kendi parçalarınız

Bir şey seçip Düzen menüsünden **Parça olarak kaydet**'e tıklayın. Parça, adını verdiğiniz pakete eklenir. Her paket `%APPDATA%\polyonga\kits` klasöründe tek bir JSON dosyasıdır, bu yüzden paylaşılabilir; Dosya menüsündeki **Parça paketi ekle** başkasınınkini ekler.

## Dosyalar

- **Projelerin** uzantısı `.polyonga`'dır. JSON metnidir ve kendi paketleriniz dışında her şeyi içerir.
- **Model ekle**, bir `.obj` dosyasının veya başka bir projenin nesnelerini açık projeye koyar. Renkler yanındaki `.mtl` dosyasından gelir; dokular alınmaz. Sınır 200.000 yüzeydir.
- **Dosyaları pencereye sürükleyerek** proje açın, model veya paket ekleyin.
- **Kopyala ve yapıştır** iki pencere arasında da çalışır.

| Dışa aktarma | |
|---|---|
| GLB | Unity, Unreal Engine, Godot ve Blender için en iyisi; renk, metal ve parlama dahil |
| OBJ | Eski programlar için; renkler yanındaki `.mtl` dosyasındadır |
| STL | 3D baskı için, renksiz. Polyonga'daki bir metre 1000 mm'dir; baskı programında küçültün |
| Resim veya sprite | Saydam arka planlı PNG; 1, 4, 8 veya 16 yön yan yana |

Kaydedilmemiş iş her 45 saniyede bir kurtarma dosyasına kopyalanır. Program çökerse sonraki açılışta size önerilir.

## Yapay zeka ile modelleme

### Claude Code

API anahtarı gerekmez. Polyonga'yı kendi yoluyla bir kez tanıtın; aşağıdaki, kurulumun kullandığı yoldur:

```powershell
claude mcp add --scope user polyonga -- "$env:LOCALAPPDATA\Programs\Polyonga\polyonga.exe" mcp
```

Sonra bir model isteyin, örneğin "Polyonga'da low poly ahşap bir ev yap". Değişiklikler açık pencerede görünür ve kendi yaptıklarınız gibi geri alınır. Pencere açık değilse Claude bellekteki bir projede çalışır ve onu dosyaya kaydeder.

Claude dosya da açabilir, kaydedebilir ve dışa aktarabilir. Var olan bir dosyanın üstüne yazmadan veya kaydedilmemiş değişiklikleri bırakmadan önce size sorması gerekir; ama bu, yapay zekaya verilmiş bir kuraldır, kilit değildir. **Claude Code açık projeyi düzenleyebilsin** ayarı pencereyle bağlantıyı kapatır.

### Penceredeki asistan

Sohbet, Claude aboneliğinden ayrı ücretlendirilen Claude API'yi kullanır. Anthropic'in `ant` programıyla oturum açın ya da anahtarı ortam değişkenine veya `%APPDATA%\polyonga\.env` dosyasına koyun:

```powershell
ant auth login   # veya ANTHROPIC_API_KEY, ant CLI: https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart
```

Claude Opus 5.6 kullanılır; Anthropic bu modelin verilerini 30 gün saklar. Bir güvenlik filtresi isteği yanlışlıkla durdurursa başka bir Claude modeli cevap verir.

## Ayarlar ve klasörler

| Yer | |
|---|---|
| `%APPDATA%\polyonga\settings.json` | Ayarlar ve son projeler |
| `%APPDATA%\polyonga\kits` | Kendi parça paketleriniz |
| `%APPDATA%\polyonga\recovery*.polyonga` | Kaydedilmemiş işin kopyaları |
| `%APPDATA%\polyonga\polyonga.log` | Hataların teknik ayrıntıları; hata bildirirken işe yarar |

Programı kaldırmak bu klasörü silmez. `POLYONGA_DATA_DIR` başka bir klasör seçer.

## Sorunlar

- **Pencere açılmıyor:** ekran kartı sürücüsünü güncelleyin. DirectX 12 veya Vulkan gerekir.
- **"makes more than 200000 faces":** bir değiştirici çok fazla yüzey üretecekti. Sayısını, düzeyini veya yuvarlaklığını azaltın.
- **Başka bir şey:** günlüğün son satırlarıyla bir [issue](https://github.com/Nitoeus/Polyonga/issues) açın. Klasör adları içerebileceği için önce göz atın.
