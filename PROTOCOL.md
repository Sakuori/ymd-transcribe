# Protocolo 1

ymd ejecuta el programa una vez por archivo, lee su salida línea a línea y lo cierra para cancelar.

## Entrada

```
ymd-transcribe --protocol 1 --audio a.pcm --model m.gguf [--backend auto|cpu] [--language es]
ymd-transcribe --version
```

| Argumento    | Qué es                                                                                       |
| ------------ | -------------------------------------------------------------------------------------------- |
| `--protocol` | Obligatorio. Con otro número, el programa se niega                                           |
| `--audio`    | Muestras mono de 16 bits a 16 kHz, little-endian y sin cabecera                              |
| `--model`    | Archivo GGUF de un modelo que admita `wavo`                                                  |
| `--backend`  | `auto`, el valor de inicio, usa la gráfica si hay una real y si no el procesador             |
| `--language` | Idioma que se habla, en ISO 639-1. Si el modelo no lo conoce, falla antes de empezar         |

Parakeet conoce sus idiomas, pero no admite que se le diga cuál oye: ahí `--language` solo comprueba.

El programa no escribe archivos ni tiene código de red.

## Salida

Un objeto JSON por línea en `stdout`, en UTF-8 y con menos de 64 KB por línea.

```
{"type":"ready","protocol":1,"device":"gpu","total_ms":3600000}
{"type":"segment","t0":0,"t1":410,"text":"Hola a todos.","words":[[0,320,"Hola"],[340,360,"a"],[370,410,"todos."]]}
{"type":"progress","done_ms":58400}
{"type":"done"}
{"type":"error","kind":"gpu","detail":"…"}
```

- **Orden:** `ready`, después `segment` y `progress`, y al final un solo `done` o `error`. Un `error` puede llegar sin `ready`.
- **Hay éxito solo con `done` y código de salida 0.** Todo lo demás es un fallo, también si el programa se cierra sin decir nada.
- **`device`:** `gpu` o `cpu`, lo que se está usando.
- **`segment`:** una frase. Los tiempos son milisegundos desde el inicio del audio, no retroceden y no pasan de `total_ms`. `words` lleva inicio, fin y texto de cada palabra.
- **`progress`:** llega tras cada trozo de audio, de un minuto como mucho.
- **`done`:** lleva `language` si el modelo dice qué idioma oyó. Parakeet no lo dice.
- **`stderr`** no forma parte del protocolo.

| `kind`     | Qué falló                                  | Qué conviene hacer                    |
| ---------- | ------------------------------------------ | ------------------------------------- |
| `gpu`      | La gráfica                                 | Repetir una vez con `--backend cpu`   |
| `model`    | El modelo falta, está dañado o no se admite | Volver a descargarlo                  |
| `audio`    | El audio falta, está vacío o se cortó      | Volver a extraerlo                    |
| `language` | El modelo no conoce el idioma              | Elegir otro idioma                    |
| `internal` | Otra cosa, como un argumento desconocido   | Mostrar `detail`                      |

`detail` es texto en inglés para un informe de error, de 300 caracteres como mucho. No repite los argumentos ni lleva rutas o texto transcrito.

## Cambios

Lo que añada un campo o un tipo de línea conserva el número: quien lee ignora lo que no conoce. Lo que cambie o quite algo lo sube.
