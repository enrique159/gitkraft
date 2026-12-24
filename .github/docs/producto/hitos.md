# Plan de entregas y criterios de salida

[Guía principal](../../agents-instructions.md) · [Alcance](alcance.md) · [Pruebas](../ingenieria/pruebas.md)

Secuencia propuesta, sin fechas comprometidas. H0 a H4 están completados en macOS arm64 y H5 está pendiente. Cada uno añade un recorrido completo desde la interfaz hasta Git. Las mejoras de seguridad, accesibilidad y consumo forman parte de cada entrega.

## H0 · Base ejecutable

**Completado el 22 de diciembre de 2026 para macOS arm64.** La versión 0.1.0 permite elegir una carpeta y ver su nombre. No lee el repositorio ni conserva la selección al cerrar.

- [x] Inicializar Git y crear el proyecto Tauri 2 con Vue 3, TypeScript estricto y Vite. Adoptar el [ejecutable del sistema](../decisiones/0001-motor-git.md) y documentar la [base del frontend](../decisiones/0002-frontend.md).
- [x] Implementar la pantalla sin repositorio, apariencia del sistema, temas claro y oscuro y diagnóstico de Git con reintento. Autorizar únicamente [dos comandos locales](../arquitectura/ipc.md).
- [x] Instalar, probar y empaquetar en una copia limpia. Verificar el arranque en desarrollo y el paquete de macOS, con Git 2.47.1 detectado. La [guía de entorno](../ingenieria/entorno.md) recoge versiones y comandos.
- [x] Pasar ocho pruebas de interfaz y cuatro de Rust, formato, tipado y Clippy. Verificar manualmente Cmd + O, cancelación, selección de carpeta, ayuda y retorno del foco. Consultar las [pruebas](../ingenieria/pruebas.md) y el [consumo medido](../ingenieria/rendimiento.md).

## H1 · Inspección local, primer producto utilizable

**Cerrado el 22 de diciembre de 2026 por decisión del promotor.** La entrega permite abrir y cambiar de repositorio, consultar cambios locales y diffs, y recorrer el historial paginado con detalles de commits. Se verificaron el repositorio vacío, un merge, los cambios preparados y pendientes de un mismo archivo, y un cambio de contexto con una lectura anterior pendiente. La inspección conservó el índice, las referencias y los archivos revisados. El perfil de desplazamiento a 60 Hz cumplió la meta medida con p95 de 18 ms. Consulta la evidencia de [pruebas](../ingenieria/pruebas.md) y [rendimiento](../ingenieria/rendimiento.md).

- [x] Abrir un repositorio de confianza, confirmar la raíz y los metadatos, identificar la rama y distinguir una sesión sin commits o con HEAD separado.
- [x] Consultar cambios locales y conflictos, separar las versiones preparada y pendiente de un archivo y previsualizar archivos sin seguimiento.
- [x] Navegar el grafo paginado y cargar bajo demanda los detalles, padres y archivos de un commit.
- [x] Revalidar los datos al recuperar el foco y ofrecer actualización manual.
- [x] Recorrer el paquete de macOS arm64 con cambios parciales, un merge y un repositorio vacío. Registrar [la comprobación y las primeras medidas](../ingenieria/pruebas.md).
- [x] Verificar en Vue que una respuesta tardía del repositorio anterior se descarta. Verificar en Git real que la inspección conserva el índice, las referencias y los archivos revisados. Consultar las [pruebas](../ingenieria/pruebas.md).
- [x] Medir el desplazamiento con un historial real cargado en macOS arm64. El [resultado a 60 Hz](../ingenieria/rendimiento.md#desplazamiento-de-h1-a-60-hz) cumple la meta de 20 ms con un p95 de 18 ms.
- **Seguimiento posterior al cierre.** La revisión asistida con VoiceOver y la evaluación completa con repositorios sintéticos habituales y grandes no se realizaron para esta entrega. Se pueden incorporar al trabajo general de accesibilidad y rendimiento, sin reabrir H1.

## H2 · Primer ciclo de edición local

**Cerrado el 22 de diciembre de 2026 para macOS arm64.** Se verificó el [paquete de escritorio de H2](../ingenieria/pruebas.md#paquete-de-escritorio-de-h2) con un repositorio temporal.

- [x] Inicializar una carpeta con una rama inicial elegida. Conservar los archivos que ya contiene y rechazar una carpeta dentro de otro repositorio.
- [x] Recordar hasta diez repositorios por defecto. Cambiar la preferencia desde Configuración; revalidar sus ubicaciones al abrir y permitir quitar uno o borrar la lista.
- [x] Preparar y retirar rutas literales. Validar el estado del índice y la versión revisada del archivo antes de escribir.
- [x] Si una ruta tiene cambios en el índice y en disco, mostrar las dos versiones antes de sustituir lo preparado.
- [x] Guardar una identidad global de GitKraft en Configuración y aplicarla a los commits de cualquier repositorio sin cambiar la configuración de Git.
- [x] Confirmar únicamente el índice, crear el primer commit y conservar el borrador cuando Git rechaza la operación.
- [x] Cubrir con Git real la inicialización, los recientes, el cambio externo tras la vista previa, el primer commit, el commit parcial y el rechazo de un hook. Cubrir en Vue la advertencia de sustitución y la conservación del borrador.
- [x] Probar la aplicación nativa con `npm run desktop`; el usuario confirma que funciona correctamente.
- [x] Revisar el paquete de escritorio con teclado, foco, temas claro y oscuro y ventana estrecha.
- **Salida automatizada.** Crear el primer commit de un repositorio. En otro, confirmar solo lo preparado y conservar cambios posteriores del mismo archivo. Un hook que rechaza el commit conserva el índice y deja visible el borrador con el estado actualizado.
- **MVP local propuesto.** H0 a H2 permiten revisar y guardar cambios locales sin depender de un proveedor remoto.

## H3 · Colaboración habitual

**Cerrado el 23 de diciembre de 2026 para macOS arm64.** El [paquete de escritorio](../ingenieria/pruebas.md#paquete-de-escritorio-de-h3) pasó el recorrido de colaboración con Git real y las pruebas de acceso por HTTPS y SSH.

- [x] Crear, cambiar, renombrar y eliminar ramas locales. Configurar su seguimiento, gestionar etiquetas locales y publicar una etiqueta elegida.
- [x] Configurar remotos y clonar. La aplicación admite HTTPS, SSH y rutas locales absolutas.
- [x] Obtener cambios, integrar mediante avance directo y publicar, explicando divergencias y rechazos.
- [x] Buscar en el historial disponible y comparar dos revisiones. La búsqueda usa los commits alcanzables desde las referencias conocidas y una paginación independiente del grafo.
- [x] Completar la matriz de autenticación HTTPS y SSH en el paquete nativo con remotos de prueba, tanto con acceso válido como rechazado. Consultar también las [medidas iniciales](../ingenieria/rendimiento.md#medidas-iniciales-de-h3).
- **Salida verificada con remoto local.** Dos clones de prueba intercambian commits y una etiqueta. Si divergen, la aplicación explica por qué no puede avanzar directamente. Ante un rechazo al publicar, conserva el trabajo y ofrece inspeccionar las diferencias.

## H4 · Integración y recuperación cotidiana

**Cerrado el 24 de diciembre de 2026 para macOS arm64.** Las seis fases funcionales y el recorrido de salida pasaron en el paquete de escritorio, incluidos conflictos de texto y binarios, rebase interrumpido, fragmento obsoleto, bloqueo por cambios locales, teclado y ambos temas. La evidencia está en [pruebas](../ingenieria/pruebas.md#paquete-de-escritorio-de-h4). El descarte por archivo y sus límites se detallan en [flujos](flujos.md#descartar-un-cambio-pendiente).

- [x] H4.1 · Preparar, retirar y descartar fragmentos de texto ligados a la vista exacta; ampliar la lectura de archivos grandes en ventanas y bloquear acciones sobre diffs incompletos.
- [x] H4.2 · Crear, inspeccionar, aplicar y eliminar stashes. Incluir archivos sin seguimiento solo al activar la casilla y restaurar staged y unstaged por separado de forma predeterminada.
- [x] H4.3 · Editar y guardar el resultado de conflictos de texto, elegir una versión completa de conflictos binarios y marcar la resolución en el índice por separado.
- [x] H4.4 · Revisar merge y rebase, bloquear la integración con cambios rastreados sin guardar, detectar colisiones y continuar o abortar operaciones interrumpidas.
- [x] H4.5 · Revisar cherry-pick, revert y amend. Permitir en amend cambiar el mensaje y añadir cambios staged de forma independiente.
- [x] H4.6 · Añadir pruebas Rust con Git real y pruebas de interfaz para fragmentos, stash, resolución de texto y revisión antes de escribir.
- [x] Completar la comprobación de salida en el paquete de escritorio, incluidos conflictos binarios, foco/teclado y temas claro y oscuro.
- **Salida verificada.** Se resolvió un conflicto de texto y se continuó; se reabrió la aplicación durante un rebase y se abortó después de revisar el efecto. También pasaron los casos de conflicto binario, fragmento obsoleto y operación con cambios previos.

## H5 · Operaciones avanzadas y distribución estable

**Implementación funcional lista para revisión en macOS arm64. La salida del hito sigue pendiente de la firma/notarización y de medidas completas con repositorios grandes.**

- [x] Consultar historial por archivo con seguimiento de renombres y blame acotado por líneas y bytes.
- [x] Consultar el reflog por páginas y crear una rama de rescate sin mover la rama actual.
- [x] Revisar reset soft, mixed y hard contra un destino versionado. Hard se bloquea si el estado local contiene cambios.
- [x] Crear, abrir y retirar worktrees. Abrir verifica el repositorio común; retirar exige limpieza y vuelve a revisar el estado.
- [x] Guardar y capturar atajos de abrir, buscar y confirmar; Rust valida y rechaza duplicados.
- [x] Añadir pruebas Rust con Git real para reflog, rescate, los tres modos de reset, renombres, blame, aislamiento entre worktrees y rechazo de retirada con archivos locales. Añadir cobertura de interfaz para capturar y usar un atajo.
- [x] Medir consultas backend en las muestras habitual (10 000 commits, 5 001 archivos) y grande (100 000 commits, 50 000 archivos, rama, merge y 1 000 cambios). Los resultados y la receta reproducible están en [rendimiento](../ingenieria/rendimiento.md#h5--muestra-y-límites).
- [ ] Medir latencia de extremo a extremo y consumo en la muestra grande según la [metodología](../ingenieria/rendimiento.md). Las lecturas nuevas ya limitan página, líneas y bytes.
- [x] Generar `.app` y `.dmg` para macOS arm64 y abrir el `.app` generado; la prueba usó el paquete sin firma.
- [ ] Firmar, notarizar e instalar el artefacto en un entorno limpio antes de declarar distribución estable. Se requiere una identidad de firma autorizada.
- **Salida funcional verificada.** La prueba de Rust recupera un commit del reflog en una rama nueva y confirma que HEAD no se mueve. El worktree mantiene un índice independiente y la retirada bloquea una copia sucia.

## Seguimiento

Al iniciar un hito, dividirlo en tareas observables y marcar el estado aquí. Al cerrarlo, enlazar pruebas, resultados de rendimiento y limitaciones conocidas. Mover una función entre hitos implica actualizar también el mapa funcional.
