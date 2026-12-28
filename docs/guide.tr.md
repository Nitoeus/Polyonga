# Polyonga kılavuzu

[English](guide.md) · **Türkçe** · [README'ye dön](../README.tr.md)

## Pencere

- **Sol:** parçalar, şekiller, sahnedeki nesneler ve yapay zeka asistanı. Kenardaki düğmeler aralarında geçiş yapar.
- **Orta:** 3D görünüm; üstünde araçlar, altında renkler.
- **Sağ:** seçili olanın ayarları. Panel seçim yapınca açılır; bölümleri katlanır, adın yanındaki düğme paneli gizler.
- **Seçimin üstü:** çoğalt, zemine indir, odaklan ve sil.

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

Hepsi ayarlardaki **Yapay zeka ayarları** düğmesinde veya sohbetteki ayar düğmesindedir. Sohbet projeyi değiştirdiyse **Geri al** yaptıklarının hepsini geri alır, **Göster** ise onları seçer.

### Başka programlar, MCP ile

API anahtarı gerekmez; program, oradaki mevcut hesabınızı kullanır. Pencerenin en üstündeki **Program bağla** düğmesine basıp Claude Code, Claude Desktop, ChatGPT ve Codex, Google Antigravity, Gemini CLI, Cursor veya VS Code'un yanındaki **Bağla**'ya basın. Sonra o programı yeniden başlatın. Polyonga onun ayarlarına tek bir kayıt ekler ve eski dosyayı önce `*.polyonga-backup` olarak kopyalar.

Yerel MCP sunucusu destekleyen diğer programlar için **MCP kaydını kopyala**'ya basıp ayarlarına yapıştırın. chatgpt.com gibi siteler yerel sunucuya ulaşamaz.

Sonra bir model isteyin, örneğin "Polyonga'da low poly ahşap bir ev yap". Değişiklikler açık pencerede görünür ve kendi yaptıklarınız gibi geri alınır. Pencere açık değilse yapay zeka bellekteki bir projede çalışır ve onu dosyaya kaydeder.

Bu programlar dosya da açabilir, kaydedebilir ve dışa aktarabilir. Yapay zekanın var olan bir dosyanın üstüne yazmadan veya kaydedilmemiş değişiklikleri bırakmadan önce size sorması gerekir; ama bu, ona verilmiş bir kuraldır, kilit değildir. **Yapay zeka programları açık projeyi düzenleyebilsin** ayarı pencereyle bağlantıyı kapatır.

### Penceredeki asistan

Yapay zekayı sohbetin üstünden seçin. Değiştirmek, aynı proje hakkında yeni bir konuşma başlatır.

| Yapay zeka | Anahtar |
|---|---|
| Claude | `ANTHROPIC_API_KEY` veya `ant auth login` ile oturum |
| Gemini | `GEMINI_API_KEY` |
| ChatGPT | `OPENAI_API_KEY` |
| OpenRouter | `OPENROUTER_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Mistral | `MISTRAL_API_KEY` |
| Ollama | Gerekmez, bilgisayarınızda çalışır |

**Anahtar dosyasını aç**, anahtarın yazılacağı `%APPDATA%\polyonga\.env` dosyasını açar; ortam değişkenleri de olur. API anahtarları aboneliklerden ayrı ücretlendirilir. **Kullanılabilir modelleri göster**, anahtarınızın kullanabildiklerini listeler; yeni bir model için Polyonga'yı güncellemek gerekmez.

**Başka yapay zeka ekle**, OpenAI uyumlu adresi olan her servisi kabul eder; örneğin `http://localhost:1234/v1` adresindeki LM Studio. Model araç kullanımını desteklemelidir. Resim göremiyorsa önizleme olmadan çalışır.

Küçük yerel modeller modelleme için çoğu zaman zayıftır. Ollama'da bağlam uzunluğunu da artırın, örneğin `OLLAMA_CONTEXT_LENGTH=32768` ile; araçlar kısa bağlama sığmaz.

Claude için Claude Opus 5.6 kullanılır; Anthropic bu modelin verilerini 30 gün saklar. Bir güvenlik filtresi isteği yanlışlıkla durdurursa başka bir Claude modeli cevap verir.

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
