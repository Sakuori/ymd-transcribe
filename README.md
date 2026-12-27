# ymd-transcribe

Programa que pasa voz a texto en tu equipo, sin enviar nada a internet. Lo usa [ymd](https://github.com/galexbh/ymd) para transcribir videos que no traen subtítulos.

No está pensado para usarse a mano: recibe audio sin comprimir y devuelve frases con sus tiempos en JSON. [PROTOCOL.md](PROTOCOL.md) describe la entrada y la salida.

## Cómo está hecho

- El motor es [wavo](https://github.com/vladkens/wavo), escrito en Rust. Usa la gráfica por Vulkan, DirectX 12 o Metal, y el procesador cuando no hay una.
- El audio se lee por trozos de un minuto: la memoria no crece con la duración.
- Sin código de red, y sin `unsafe` propio. La CI transcribe en Linux con la red cortada.

El modelo no viene incluido. ymd usa [Parakeet Ultra](https://huggingface.co/handy-computer/parakeet-ultra-gguf), de NVIDIA, con licencia [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Cubre 25 idiomas europeos.

## Desarrollo

```sh
cargo test                                          # sin modelo
YMD_TRANSCRIBE_MODEL=/ruta/al/modelo.gguf \
  cargo test --release -- --include-ignored         # transcribe de verdad
```

`tests/jfk.pcm` es un fragmento del discurso inaugural de John F. Kennedy, de 1961, en el dominio público.

## Licencia

[MIT](LICENSE). Cada paquete incluye las licencias de las bibliotecas que lleva dentro.
