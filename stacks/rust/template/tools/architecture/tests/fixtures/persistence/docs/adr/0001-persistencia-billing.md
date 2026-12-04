# ADR 0001: billing persiste en PostgreSQL

| Campo | Valor |
|---|---|
| Estado | Aceptado |
| Tema | persistencia |
| Contextos | `billing` |

## Decisión

`billing` persiste en PostgreSQL.

## Alternativas consideradas

| Alternativa | A favor | En contra | Por qué no |
|---|---|---|---|
| MongoDB | esquema flexible | reportes | los reportes |

## Disparadores de reevaluación

| Señal | Dónde se observa | Umbral | Qué se revisa |
|---|---|---|---|
| latencia p95 | métricas | > 200 ms | el índice |
