# Yeni kullanıcılarla deneme

Polyonga'yı hiç kullanmamış kişilerin 10 dakika içinde bir model dışa aktarıp aktaramadığını gösterir. Büyük sorunları bulmak için üç ile beş kişi yeter.

## Önce

- Polyonga'yı hiç görmemiş kişiler seçin. Başka bir 3B program bilip bilmediklerini not edin.
- Programı boş bir ayar klasörüyle, ilk kez açılıyormuş gibi başlatın. PowerShell'de, programın klasöründe:

```powershell
$env:POLYONGA_DATA_DIR = "$env:TEMP\polyonga-test-1"; .\polyonga.exe
```

- Turun yeniden çıkması için her kişide başka bir sayı kullanın. Kendi ayarlarınıza dokunulmaz.

## Görev

Bunu yüksek sesle okuyun ve süreyi başlatın:

> Bir ev ve en az iki başka şeyle küçük bir sahne kur. Bir rengi değiştir. Sonra modeli masaüstüne GLB dosyası olarak kaydet.

Yardım etmeyin, açıklama yapmayın. Kişilerden ne aradıklarını sesli söylemelerini isteyin. 10 dakika dolunca süreyi durdurun, ama isterlerse bitirsinler.

## Notlar

Her kişi için bir satır:

| Kişi | 3B biliyor | Turu bitirdi | İlk nesne süresi | Renk değiştirme süresi | Dışa aktarma süresi | Nerede takıldı |
|---|---|---|---|---|---|---|
| 1 | | | | | | |
| 2 | | | | | | |
| 3 | | | | | | |
| 4 | | | | | | |
| 5 | | | | | | |

Sonunda sorun: En zor yer neresiydi? Neyi başka bir yerde aradın?

## Sonuç

Beş kişiden en az dördü ya da üç kişinin hepsi 10 dakika içinde dışa aktarırsa hedefe ulaşılmıştır. İki kişinin takıldığı yer, hedefe ulaşılsa bile düzeltilmeye değer.

İsim yazmayın. `%TEMP%` içindeki deneme klasörleri sonradan silinebilir.
