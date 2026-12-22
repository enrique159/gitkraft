# Plan de entregas y criterios de salida

[Guía principal](../../agents-instructions.md) · [Alcance](alcance.md) · [Pruebas](../ingenieria/pruebas.md)

Secuencia propuesta, sin fechas comprometidas. H0 está completado en macOS arm64. H1 a H5 están pendientes. Cada uno añade un recorrido completo desde la interfaz hasta Git. Las mejoras de seguridad, accesibilidad y consumo forman parte de cada entrega.

## H0 · Base ejecutable

**Completado el 22 de diciembre de 2026 para macOS arm64.** La versión 0.1.0 permite elegir una carpeta y ver su nombre. No lee el repositorio ni conserva la selección al cerrar.

- [x] Inicializar Git y crear el proyecto Tauri 2 con Vue 3, TypeScript estricto y Vite. Adoptar el [ejecutable del sistema](../decisiones/0001-motor-git.md) y documentar la [base del frontend](../decisiones/0002-frontend.md).
- [x] Implementar la pantalla sin repositorio, apariencia del sistema, temas claro y oscuro y diagnóstico de Git con reintento. Autorizar únicamente [dos comandos locales](../arquitectura/ipc.md).
- [x] Instalar, probar y empaquetar en una copia limpia. Verificar el arranque en desarrollo y el paquete de macOS, con Git 2.47.1 detectado. La [guía de entorno](../ingenieria/entorno.md) recoge versiones y comandos.
- [x] Pasar ocho pruebas de interfaz y cuatro de Rust, formato, tipado y Clippy. Verificar manualmente Cmd + O, cancelación, selección de carpeta, ayuda y retorno del foco. Consultar las [pruebas](../ingenieria/pruebas.md) y el [consumo medido](../ingenieria/rendimiento.md).

## H1 · Inspección local, primer producto utilizable

- Abrir un repositorio de confianza, mostrar rama y estado, distinguir ambas partes de un archivo parcialmente preparado y consultar su diff.
- Navegar por el grafo paginado, seleccionar un commit y leer su resumen y archivos bajo demanda. Detectar cambios externos con actualización manual como respaldo.
- **Salida.** Recorrer un repositorio vacío, otro con un merge y otro con cambios parciales. Al cambiar de carpeta durante una lectura no aparece información de la anterior. No cambian el contenido del índice, las referencias ni los archivos de trabajo. Registrar tiempos y memoria.

## H2 · Primer ciclo de edición local

- Inicializar repositorios, recordar recientes de forma controlada, preparar y retirar archivos, configurar identidad local explícitamente y crear commits.
- **Salida.** Crear el primer commit de un repositorio. En otro, confirmar solo lo preparado y conservar cambios posteriores del mismo archivo. Un hook que rechaza el commit deja visible el borrador y el estado actualizado.
- **MVP local propuesto.** H0 a H2 permiten revisar y guardar cambios locales sin depender de un proveedor remoto.

## H3 · Colaboración habitual

- Trabajar con ramas, etiquetas, remotos y seguimiento. Clonar, ejecutar fetch, integrar mediante avance directo y publicar. Añadir comparación y búsqueda en el historial.
- **Salida.** Dos clones de prueba intercambian commits mediante un remoto local. Si divergen, la aplicación explica por qué no puede avanzar directamente. Ante un rechazo al publicar, conserva el trabajo y ofrece inspeccionar las diferencias.

## H4 · Integración y recuperación cotidiana

- Preparar fragmentos, descartar cambios con vista previa, administrar stash y ejecutar merge, rebase, cherry-pick, revert y amend.
- **Salida.** Resolver un conflicto de texto y continuar. En otra prueba, cerrar y volver a abrir durante un rebase y abortarlo tras revisar el efecto. Verificar además un conflicto binario, un fragmento obsoleto y una operación con cambios previos.

## H5 · Operaciones avanzadas y distribución estable

- Incorporar historial por archivo, blame, reflog, recuperación por rama, reset guiado y gestión de worktrees. Consolidar opciones de teclado y rendimiento en repositorios grandes.
- **Salida.** Recuperar un commit desde una entrada existente del reflog sin mover la rama actual. Demostrar aislamiento entre worktrees y completar la [verificación de distribución](../ingenieria/distribucion.md) para cada plataforma anunciada.

## Seguimiento

Al iniciar un hito, dividirlo en tareas observables y marcar el estado aquí. Al cerrarlo, enlazar pruebas, resultados de rendimiento y limitaciones conocidas. Mover una función entre hitos implica actualizar también el mapa funcional.
