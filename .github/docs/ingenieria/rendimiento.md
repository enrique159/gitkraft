# Rendimiento y consumo de recursos

[Guía principal](../../agents-instructions.md) · [Arquitectura](../arquitectura/estructura.md) · [Pruebas](pruebas.md)

El objetivo es mantener una interfaz fluida con el menor consumo sostenido posible. **Los siguientes valores son metas iniciales propuestas, pendientes de medición.** Revisarlos tras H0 y H1 por plataforma, conservando la línea base y el motivo de cada ajuste.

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

### Contexto de H0

Medición local del 22 de diciembre de 2026 en Apple M2 con 8 GiB, macOS 27.2.1, WebKit del sistema y Git 2.47.1. Ventana de 1040 × 700 a escala 2, tema oscuro, aplicación de distribución abierta desde macOS, sin servidor de desarrollo, sin repositorio y sin interacción. Consultar las [versiones de compilación](entorno.md).

Después de al menos 30 s de estabilización se registraron 61 muestras con `ps`, una por segundo durante un minuto. Se sumó RSS del binario y los procesos WebContent, GPU y Networking iniciados con la ventana. El porcentaje de CPU es el incremento de tiempo acumulado de los cuatro procesos dividido entre el intervalo de pared y multiplicado por 100.

La suma de RSS puede contar páginas compartidas varias veces y variar con la compresión de memoria. Es una observación de la bienvenida, independiente de las metas para repositorios abiertos. Falta medir las latencias y la actividad en segundo plano de H1.

El paquete local de macOS ocupó 6,80 MiB según Tauri. Los archivos de producción de Vite sumaron 79 423 bytes sin comprimir, incluidos 73 442 bytes de JavaScript.
