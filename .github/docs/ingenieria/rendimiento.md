# Rendimiento y consumo de recursos

[Guía principal](../../agents-instructions.md) · [Arquitectura](../arquitectura/estructura.md) · [Pruebas](pruebas.md)

El objetivo es mantener una interfaz fluida con el menor consumo sostenido posible. **Los siguientes valores son metas iniciales propuestas.** El registro recoge las mediciones disponibles por escenario y plataforma.

## Metas iniciales

| Escenario | Indicador | Meta provisional |
| --- | --- | --- |
| Inicio sin repositorio | Desde lanzamiento hasta que el selector responde, en caliente | p95 ≤ 1,5 s |
| Repositorio habitual | Desde selección autorizada hasta rama y lista de cambios utilizables | p95 ≤ 800 ms |
| Historial habitual | Desde abrir la vista hasta las primeras 100 filas disponibles | p95 ≤ 500 ms |
| Archivo de texto de 100 KiB | Desde selección hasta primer bloque de diff legible | p95 ≤ 250 ms |
| Desplazamiento en historial grande | Tiempo entre fotogramas durante desplazamiento continuo a 60 Hz | p95 ≤ 20 ms |
| Repositorio habitual en reposo | CPU media del conjunto durante 60 s sin interacción ni cambios | < 1 % de un núcleo lógico |
| Repositorio habitual en reposo | Memoria residente atribuible al conjunto de procesos | ≤ 200 MiB como referencia inicial |
| Cierre y reapertura | Recursos tras 20 cambios de repositorio | Sin crecimiento sostenido de procesos, observadores o memoria retenida |

## Cómo medir

1. Compilar en modo de distribución, sin servidor de desarrollo, herramientas de depuración ni trazas detalladas. Registrar revisión, sistema, CPU, memoria, almacenamiento, escala de pantalla, WebView, Git y herramienta de medición.
2. Generar repositorios sintéticos con semilla fija y guardar su receta junto a las pruebas. En el caso habitual usar 10 000 commits, 5 000 archivos rastreados y 20 cambios. En el grande, 100 000 commits, 50 000 archivos, ramas y merges, y 1 000 cambios. Preparar aparte un texto de 10 MiB, una línea muy larga y un binario.
3. Separar primera ejecución y ejecuciones en caliente. Para latencias, realizar al menos 30 repeticiones por escenario en caliente e informar mediana y percentil 95. Marcar el momento en que el resultado está pintado y responde al teclado. Medir proceso Git, análisis, transporte y renderizado por separado para localizar el coste.
4. Atribuir consumo al proceso Rust, la WebView y los subprocesos de Git. Registrar la métrica nativa empleada, memoria compartida, pico y valor estabilizado. Evitar contar dos veces páginas compartidas cuando la herramienta lo permita. Comparar únicamente ejecuciones con metodología equivalente.
5. Para reposo, esperar 30 s tras completar las tareas y observar el minuto siguiente. Contar procesos Git iniciados, solicitudes IPC y despertares. Repetir con la ventana en segundo plano. En ausencia de cambios, esperar cero consultas periódicas a Git.
6. Ante una regresión, repetir en el mismo equipo con la revisión anterior. Si persiste, documentar la causa y el efecto antes de modificar el presupuesto.

## Límites de trabajo propuestos

- Cargar el estado antes de precalcular estadísticas. Deduplicar refrescos y agrupar ráfagas del observador. Si observar un árbol cuesta demasiado, priorizar invalidación al recuperar foco y actualización manual.
- Solicitar 100 commits por página inicialmente. Evitar volver a recorrer el historial completo con cada página. Virtualizar filas y conservar un margen acotado. Usar datos inmutables y reactividad superficial en colecciones grandes según la [guía de rendimiento de Vue](https://vuejs.org/guide/best-practices/performance.html).
- Limitar la primera presentación del diff a 1 MiB o 5 000 líneas, lo que ocurra primero. Acotar también líneas individuales y salida del proceso antes de materializarla. Mostrar el límite y permitir lectura incremental. No aplicar parches truncados.
- Empezar con dos lecturas Git simultáneas como máximo y ajustar con métricas. Cancelar solicitudes obsoletas. Priorizar la interacción actual frente a precargas, resaltado y estadísticas.
- Asignar un límite de bytes a las cachés. Invalidar por versión, descartar primero las entradas menos usadas y liberar datos al cerrar. Medir el coste de cada dependencia en el paquete, al arrancar y en reposo.

## Registro de resultados

Usar una fila por escenario y revisión. Informar por separado si se excede una meta o se detecta una regresión aunque se cumpla la meta.

| Revisión y entorno | Escenario y muestra | Unidad | Mediana / p95 o media / pico | Diferencia con la base | Observación |
| --- | --- | --- | --- | --- | --- |
| H0 · 0.1.0 en macOS arm64 | Reposo de bienvenida, 60 s | MiB RSS | 43,98 / 68,23 | Primera referencia | Suma de cuatro procesos |
| H0 · 0.1.0 en macOS arm64 | Reposo de bienvenida, 60 s | % de un núcleo | 0,42 de media | Primera referencia | 0,25 s de CPU acumulada |
| H1 · 0.1.0 en macOS arm64 | Desplazamiento a 60 Hz con 3 240 commits cargados | ms entre fotogramas | 17 / 18 en ambas pasadas | Primera referencia a 60 Hz | **Cumple la meta de p95 ≤ 20 ms en esta muestra** |

### Contexto de H0

Medición local del 22 de diciembre de 2026 en Apple M2 con 8 GiB, macOS 27.2.1, WebKit del sistema y Git 2.47.1. Ventana de 1040 × 700 a escala 2, tema oscuro, aplicación de distribución abierta desde macOS, sin servidor de desarrollo, sin repositorio y sin interacción. Consultar las [versiones de compilación](entorno.md).

Después de al menos 30 s de estabilización se registraron 61 muestras con `ps`, una por segundo durante un minuto. Se sumó RSS del binario y los procesos WebContent, GPU y Networking iniciados con la ventana. El porcentaje de CPU es el incremento de tiempo acumulado de los cuatro procesos dividido entre el intervalo de pared y multiplicado por 100.

La suma de RSS puede contar páginas compartidas varias veces y variar con la compresión de memoria. Es una observación de la bienvenida, independiente de las metas para repositorios abiertos. La referencia de bienvenida se conserva para repetir la comparación con la misma metodología.

El paquete local de macOS ocupó 6,80 MiB según Tauri. Los archivos de producción de Vite sumaron 79 423 bytes sin comprimir, incluidos 73 442 bytes de JavaScript.

### Primera comprobación de H1

Mediciones puntuales del 22 de diciembre de 2026 en macOS 27.2.1 arm64 con Git 2.47.1 y repositorios sintéticos. Los tiempos son del adaptador Rust en `cargo test -- --nocapture`. El cronómetro incluye procesos Git y análisis, sin selector, transporte IPC ni renderizado.

| Escenario | Muestra | Resultado |
| --- | --- | --- |
| Abrir sesión y consultar estado | Repositorio vacío | 39,4 ms |
| Abrir sesión y consultar estado | Un commit y un archivo parcialmente preparado | 30,8 ms |
| Primera página de historial | 103 commits y un merge | 22,4 ms |
| Diff preparado | Archivo de una línea | 9,8 ms |
| Memoria del paquete | Repositorio vacío abierto, lectura puntual de cuatro procesos con `ps` | 79,9 MiB RSS sumada |

### Desplazamiento de H1 a 60 Hz

Se usó un paquete de escritorio de producción con instrumentación temporal en macOS arm64, con WebKit del sistema y Git 2.47.1. El equipo estaba conectado a la corriente, con el modo de bajo consumo desactivado. El historial de un repositorio local de solo lectura tenía 3 240 commits cargados en 33 páginas. La ventana estaba visible y enfocada. El área del grafo medía 388 × 460 px CSS a escala 1.

Cada pasada recorrió tres tramos de cuatro segundos a unos 2 000 px CSS por segundo. Se midió el intervalo entre callbacks de `requestAnimationFrame`. La cadencia media fue de 60 fotogramas por segundo durante el desplazamiento en ambas pasadas. Se registraron 1 440 intervalos en total y ocho superaron los 20 ms. La vista mantuvo montadas hasta 28 filas y cubrió toda el área visible durante el recorrido.

El índice, `HEAD`, las referencias, el estado y las 5 576 rutas comprobadas coincidieron antes y después de la prueba. Queda por repetir la medición con las muestras sintéticas definidas en esta guía, medir las latencias de extremo a extremo de apertura, primera página y diff, y registrar CPU, memoria y liberación de recursos en los escenarios de reposo y reapertura.


### Medidas iniciales de H3

Una ejecución optimizada de las pruebas Rust en macOS 27.2.1 arm64 con Git 2.47.1 midió 27,0 ms para encontrar una coincidencia situada más allá de la primera página de un historial sintético de 107 commits. Comparar dos revisiones y obtener el diff de un archivo tardó 21,3 y 21,5 ms al probar cada dirección.

La medición usa `Instant` en la prueba `searches_beyond_graph_page_and_compares_in_both_directions`, fuera de la creación del repositorio. Incluye los subprocesos Git y no incluye transporte IPC ni renderizado. Es una muestra funcional. Quedan pendientes las distribuciones de latencias con los historiales habituales y grandes descritos en esta guía.

### H5 · Muestra y límites

En release, una prueba Rust local con Git 2.47.1 en macOS 27.2.1 arm64 usó 30 repeticiones calientes sobre 10 000 commits y 5 001 archivos. Mediana/p95: inicio de sesión 18,1/18,7 ms; `status` 15,4/15,8 ms; primera página de historial 45,9/48,7 ms; historial por archivo 64,0/65,3 ms; blame de una línea 6,6/9,9 ms; reflog 15,1/15,5 ms; lista de un worktree 13,8/14,1 ms. `Instant` incluye los subprocesos Git y el análisis Rust. No incluye el transporte IPC, el renderizado ni consumo sostenido.

La muestra grande se generó localmente mediante `git fast-import`, con marcas y contenido deterministas: 100 000 commits alcanzables, 50 000 archivos rastreados, una rama lateral, un merge y 1 000 cambios sin preparar. Los archivos se repartieron en subdirectorios para no reconstruir un árbol plano de 50 000 entradas con cada commit. En 30 repeticiones calientes, mediana/p95: inicio de sesión 17,8/18,1 ms; `status` 243,8/247,1 ms; primera página de historial 334,8/342,0 ms; historial por archivo 322,1/330,6 ms; blame de una línea 5,9/6,3 ms; reflog 15,3/15,7 ms; lista de un worktree 229,7/273,1 ms. El benchmark completo terminó en 47,3 s.

Para repetir la muestra grande desde `src-tauri`:

```sh
GITKRAFT_H5_LARGE=1 GITKRAFT_H5_COMMITS=100000 GITKRAFT_H5_FILES=50000 cargo test --release --bin gitkraft measure_h5_history_and_file_queries_in_a_synthetic_repository -- --ignored --nocapture
```

Estas latencias usan `Instant` en el backend e incluyen los subprocesos Git y el análisis Rust; no incluyen transporte IPC ni renderizado. Falta medir la latencia de extremo a extremo y consumo de Rust, WebView y Git en el escenario grande. El historial por archivo y el reflog presentan 100 entradas por página. Blame limita cada respuesta a 2 000 líneas y 4 MiB; la interfaz virtualiza las filas que mantiene montadas. Al consultar worktrees, Git limita la salida a 4 MiB y Rust solicita el estado de cada copia antes de habilitar la retirada.

### Comprobación inicial de H4

En modo release, leer el diff unstaged de un archivo de texto de 100 KiB en un repositorio temporal con Git real registró 30 repeticiones: mediana de 12,05 ms y p95 de 12,32 ms. El tiempo incluye el proceso Git y el análisis Rust; no incluye IPC ni renderizado. Es una medida puntual del backend, no una medición de la interfaz ni del paginado acumulado hasta 16 MiB. La prueba manual ignorada `measure_local_diff` reproduce este escenario.
