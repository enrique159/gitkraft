# Contratos entre Vue y Rust

[Guía principal](../../agents-instructions.md) · [Arquitectura](estructura.md) · [Seguridad](seguridad.md)

El IPC es la comunicación entre procesos de Tauri. Solo los dos comandos de H0 están implementados. Las operaciones de H1 y H2 son propuestas.

## Contrato vigente en H0

La [capacidad main](../../../src-tauri/capabilities/main.json) autoriza dos comandos locales sin argumentos de usuario. El [cliente TypeScript](../../../src/shared/ipc/desktop.ts) valida las respuestas del [backend Rust](../../../src-tauri/src/main.rs).

| Comando | Éxito | Fallo |
| --- | --- | --- |
| `check_git` | Objeto con `version` de tipo cadena | Código `GIT_UNAVAILABLE`, `GIT_TIMEOUT` o `GIT_FAILED` |
| `select_folder` | Nombre visible de la carpeta o `null` si el diálogo no devuelve selección | Un error de transporte muestra un aviso genérico |

El selector usa rfd directamente en Rust. La WebView no recibe permisos de lectura, escritura ni ejecución. La etiqueta devuelta nunca se reutilizará como autorización para abrir un repositorio. En H1 se necesitará una sesión nativa. En navegador, los dos comandos se sustituyen por una vista de demostración identificada como tal.

## Transporte

- Usar [comandos de Tauri e invoke](https://v2.tauri.app/develop/calling-rust/) para peticiones con resultado único. Nombres de comando en `snake_case`. Argumentos y datos JSON en `camelCase`, con conversión explícita desde Rust.
- Para progreso ordenado o resultados por bloques, usar [canales de Tauri](https://v2.tauri.app/develop/calling-frontend/). Limitar tamaño y frecuencia. Reservar eventos dirigidos a la ventana correspondiente para avisos breves de invalidación.
- Eliminar suscripciones al desmontar vistas. La resolución de la petición es la referencia para el resultado final. Un evento de progreso no prueba que la operación terminó.

## Operaciones candidatas

| Comando | Entrada principal | Resultado mínimo |
| --- | --- | --- |
| `open_repository` | Selección nativa autorizada asociada a la ventana | Sesión, nombre visible, tipo de repositorio |
| `get_status` | Sesión | Versión, HEAD, operación activa, rutas y estado por lado |
| `list_commits` | Sesión, consulta, cursor y límite | Filas, padres, referencias y siguiente cursor opcional |
| `get_commit` | Sesión e identificador de commit validado | Mensaje, autor, padres y resumen de cambios |
| `get_diff` | Sesión, comparación, archivo y versión | Bloques limitados o descripción de binario, límite o incompatibilidad |
| `stage_files` / `unstage_files` | Sesión, versión esperada e identificadores de archivos | Resultado e invalidaciones |
| `create_commit` | Sesión, versión esperada del índice y HEAD, mensaje | Identificador resultante e invalidaciones |

## Ejemplo de intercambio

Petición para preparar un archivo ya revisado. La clave `request` corresponde al parámetro del comando Rust.

```json
{
  "request": {
    "requestId": "req-17",
    "repoId": "repo-2",
    "expectedVersion": "state-41",
    "fileIds": ["file-7"]
  }
}
```

Si el archivo en disco cambió, rechazar la petición antes de modificar el índice. Ejemplo de error serializado como rama `Err` del resultado.

```json
{
  "requestId": "req-17",
  "code": "STATE_CHANGED",
  "operation": "stage_files",
  "recovery": "refresh",
  "effects": "none"
}
```

## Invariantes

- `requestId` correlaciona una llamada. `repoId` identifica una sesión autorizada para la ventana. `fileId` referencia una ruta original dentro de esa sesión. Ningún identificador sustituye una comprobación de permisos.
- Versionar las instantáneas relevantes. Antes de mutar, validar bajo la cola correspondiente los datos de los que depende la acción, incluidos los archivos seleccionados. Un contador de eventos del observador es insuficiente.
- Un cursor pertenece a la consulta y a la instantánea que lo originaron. Limitarlo en Rust, invalidarlo al cambiar filtros y rechazar valores desconocidos. Separar la versión del estado local de la del historial para no reiniciar el grafo en cada edición.
- El cliente ignora resultados de otra sesión o selección anterior. Tras una mutación cuya respuesta se perdió, consultar el estado antes de permitir un nuevo intento.
- Los identificadores de objetos Git son cadenas completas y opacas. Los identificadores abreviados, rutas visibles y textos traducidos sirven para presentación.

## Fallos y recuperación

| Código propuesto | Acción de la interfaz |
| --- | --- |
| `GIT_UNAVAILABLE` | Mostrar diagnóstico de instalación o compatibilidad |
| `REPOSITORY_UNAVAILABLE` | Permitir volver a abrir o elegir otra ubicación |
| `STATE_CHANGED` | Recargar y repetir la revisión |
| `INDEX_LOCKED` | Informar de otra operación y ofrecer reintento manual |
| `AUTH_REQUIRED` | Explicar cómo comprobar el mecanismo de credenciales |
| `CONFLICT` | Abrir el flujo de resolución solo si Git confirma un conflicto |
| `LIMIT_REACHED` | Mostrar resumen y ofrecer una lectura acotada |
| `CANCELLED` | Indicar hasta dónde llegó la operación |
| `GIT_FAILED` | Dar un diagnóstico depurado y una vía de inspección |

El campo `effects` distingue `none`, `partial` y `unknown` en errores. Si hay efectos posibles, refrescar antes de sugerir acciones. Traducir por código en Vue. Evitar que la salida completa del proceso llegue al usuario o al registro de la aplicación. Probar ambos extremos con las mismas muestras JSON.
