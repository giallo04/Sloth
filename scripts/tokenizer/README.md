# Tokenizer BPE di riferimento (D-32)

`o200k_base.tiktoken.gz` e' il vocabolario `o200k_base` di OpenAI [tiktoken](https://github.com/openai/tiktoken), licenza MIT (vedi `LICENSE`). Decompresso ha SHA-256 `446a9538cb6c348e3516120d7c08b09f57c36495e2acfffe59a5bf8b0cfb1a2d`, lo stesso dichiarato da tiktoken; lo script lo verifica a ogni esecuzione.

E' un **riferimento fisso** per confrontare prima e dopo, non il conteggio di uno specifico modello. Serve la libreria: `pip install tiktoken==0.14.0`. Il vocabolario e' locale: nessun download durante la misura.
