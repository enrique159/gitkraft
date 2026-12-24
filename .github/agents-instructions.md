# Guía de trabajo de GitKraft

GitKraft es un cliente gráfico de Git para escritorio. Su objetivo es que una persona pueda entender qué cambió, decidir qué incluir en un commit y colaborar con otras personas sin perder trabajo ni mantener procesos costosos en segundo plano.

**Estado del proyecto** — H0 a H4 completados en macOS arm64. Se pueden revisar y confirmar cambios locales, colaborar con remotos e integrar o recuperar trabajo. El paquete de escritorio pasó las pruebas de autenticación HTTPS y SSH con remotos de prueba. Consulta el [plan de hitos](docs/producto/hitos.md) y el [entorno](docs/ingenieria/entorno.md) para probar y empaquetar.

## Qué está decidido

- **Requisitos de producto.** Tauri 2.x, Rust y Vue. La experiencia debe ser visual, fácil de aprender, útil en el trabajo diario y ligera en CPU y memoria. Las tareas locales deben funcionar sin cuenta y sin conexión cuando los objetos necesarios ya estén disponibles.
- **Base adoptada.** Vue 3 con TypeScript estricto, Composition API y Vite. Rust como único punto de acceso a Git, inicialmente mediante el ejecutable del sistema. El [registro de decisiones](docs/decisiones/README.md) distingue las propuestas de las decisiones aceptadas.
- **Prioridad.** Primero proteger el trabajo y representar fielmente el estado de Git. Después, responder rápido y hacer comprensibles las operaciones. Medir el coste de cada mejora visual.
- **Alcance.** Empezar con la inspección local y avanzar hasta cubrir edición del índice, historial, ramas, colaboración, conflictos y recuperación. Los [hitos](docs/producto/hitos.md) definen cuándo se puede dar por terminada cada entrega.

## Qué leer según la tarea

Empieza por la fila correspondiente. Si una tarea atraviesa varias capas, consulta también los contratos de las capas afectadas.

| Tarea | Documentos |
| --- | --- |
| Decidir si una función pertenece al producto | [Visión y alcance](docs/producto/alcance.md) · [Hitos y criterios de salida](docs/producto/hitos.md) |
| Diseñar o modificar una operación | [Flujos y casos límite](docs/producto/flujos.md) · [Integración con Git](docs/arquitectura/git.md) |
| Construir paneles, navegación o controles | [Interfaz](docs/diseno/interfaz.md) · [Accesibilidad y teclado](docs/diseno/accesibilidad.md) |
| Dibujar el historial o comparar commits | [Grafo de commits](docs/diseno/grafo.md) |
| Mostrar cambios, preparar fragmentos o resolver conflictos | [Diff y conflictos](docs/diseno/diff.md) |
| Distribuir código entre Vue, Rust y Tauri | [Arquitectura](docs/arquitectura/estructura.md) · [Contratos IPC](docs/arquitectura/ipc.md) |
| Abrir repositorios, ejecutar procesos o tratar credenciales | [Seguridad](docs/arquitectura/seguridad.md) · [Integración con Git](docs/arquitectura/git.md) |
| Investigar consumo, esperas o repositorios grandes | [Rendimiento y medición](docs/ingenieria/rendimiento.md) |
| Preparar el entorno o añadir dependencias | [Entorno](docs/ingenieria/entorno.md) · [Decisiones](docs/decisiones/README.md) |
| Implementar o revisar cambios | [Convenciones](docs/ingenieria/convenciones.md) · [Pruebas](docs/ingenieria/pruebas.md) |
| Preparar una versión | [Distribución y verificación](docs/ingenieria/distribucion.md) |

## Reglas para agentes y colaboradores

1. Lee el estado del árbol de trabajo antes de editar. Conserva los cambios ajenos. No uses el repositorio de desarrollo ni repositorios personales para ensayar acciones Git que modifican datos.
2. Acota el cambio al flujo solicitado. Documenta en español y usa inglés para identificadores de código. Mantén los nombres de Git cuando aporten precisión.
3. Centraliza el acceso nativo en Rust. La interfaz solicita operaciones tipadas. Nunca expongas una terminal genérica, argumentos arbitrarios de Git ni permisos amplios para resolver un problema puntual.
4. Distingue `HEAD`, índice y directorio de trabajo. No descartes, prepares ni publiques cambios implícitamente. Explica el alcance de una operación destructiva antes de confirmarla y comprueba que el estado sigue vigente al ejecutarla.
5. Mantén la interfaz utilizable durante operaciones largas. Acota procesos, lecturas, mensajes, cachés y nodos visibles. Limpia recursos al cambiar de repositorio o cerrar una vista.
6. Presenta contenido del repositorio como datos no confiables. Excluye secretos, rutas privadas y contenido del usuario de registros, capturas y datos de prueba.
7. Antes de añadir una dependencia, explica su propósito, alternativas y coste. Registra las decisiones que cambien arquitectura, seguridad, distribución o requisitos del usuario.
8. Implementa y prueba juntos el caso normal, la ausencia de datos y al menos un fallo relevante. Indica qué verificaste, qué quedó sin verificar y por qué. Nunca informes de pruebas o mediciones que no se ejecutaron.

## Cuándo dar por terminado un cambio

- [ ] Se puede reproducir el resultado usando los criterios del flujo o hito correspondiente.
- [ ] Los cambios de contrato están reflejados en Rust, TypeScript, pruebas y documentación aplicables.
- [ ] Las acciones con efectos secundarios conservan los datos que quedan fuera de su alcance.
- [ ] En cambios visuales se comprobó teclado, foco, tema y estados de espera y error. En rutas de uso frecuente se comparó el coste antes y después.
- [ ] Se revisó el conjunto de cambios y se excluyeron artefactos generados, datos personales y modificaciones accidentales.

Para cambios exclusivamente documentales, comprueba rutas relativas, enlaces internos, ejemplos y coherencia entre alcance, decisiones y estado real. Al crear una guía nueva, enlázala desde esta tabla o desde el índice de su sección.
