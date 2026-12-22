# Arquitectura de la aplicación

[Guía principal](../../agents-instructions.md) · [Contratos IPC](ipc.md) · [Decisiones](../decisiones/README.md)

## Responsabilidades

| Capa | Responsabilidad | Límite |
| --- | --- | --- |
| Vue 3 | Pantallas, navegación, foco, selección, borradores y preferencias visuales | La vista no ejecuta procesos ni deduce resultados de Git por su cuenta |
| Cliente IPC en TypeScript | Serializar peticiones, interpretar respuestas y administrar suscripciones | Único acceso del frontend a comandos y canales de Tauri |
| Tauri 2 | Ventanas, ciclo de vida, permisos y entrada de comandos | Adaptadores pequeños que validan y delegan |
| Aplicación en Rust | Casos de uso, validación de contexto, coordinación, cancelación y errores | Reutilizable desde pruebas sin iniciar una ventana |
| Dominio en Rust | Estado del repositorio, comparaciones, operaciones permitidas y reglas de decisión | Independiente de Vue, del transporte y de textos de consola |
| Adaptadores nativos | Git, configuración local, observación de archivos y recursos del sistema | Traducen formatos, limitan recursos y conservan la semántica de la plataforma |

Tauri integra la interfaz en la WebView del sistema y conecta el frontend con Rust. Evitar un servidor HTTP local en producción para intercambiar datos internos. Consultar el [modelo de procesos de Tauri](https://v2.tauri.app/concept/process-model/).

## Estructura propuesta

Crear directorios a medida que exista código que los necesite. En H0, `src/App.vue` compone la ventana, `features/repositories` contiene la bienvenida y `shared` agrupa estilos, iconos y cliente IPC. Rust concentra los comandos en `src-tauri/src/main.rs` y el diagnóstico en `src-tauri/src/git.rs`. El siguiente esquema describe el crecimiento previsto.

```text
src/
  app/                   inicio, navegación y ciclo de vida
  features/
    repositories/        apertura, activos y recientes
    changes/             estado, diff, índice y commit
    history/             grafo y detalle
    branches/            referencias y seguimiento
    sync/                remotos y transferencias
    conflicts/           resolución y continuación
  shared/
    ui/                  controles accesibles reutilizables
    ipc/                 cliente tipado y contratos compartidos
    styles/              temas y variables visuales
src-tauri/
  capabilities/          permisos por ventana
  src/
    lib.rs               composición de la aplicación
    commands/            frontera de Tauri
    application/         casos de uso y sesiones
    domain/              tipos y reglas Git
    infrastructure/      ejecutor de Git, disco y observadores
  tests/                 integración con repositorios temporales
```

En el frontend, mantener componentes, composables y pruebas junto a cada función. Pasar a `shared` solo componentes con consumidores independientes. Evitar un almacén global con el historial, todos los diffs o copias de cada repositorio.

## Ciclo de vida de un repositorio

1. El selector nativo devuelve una ubicación al backend. Rust verifica el alcance y la confianza, identifica el directorio de trabajo y el directorio Git común y entrega un identificador opaco de sesión.
2. Vue solicita datos para la vista activa. Rust devuelve una instantánea con versión y solo los campos necesarios. El disco y Git siguen siendo la fuente de verdad.
3. Un observador o una operación propia invalida los datos afectados. Agrupar avisos repetidos y consultar de nuevo. Protegerse de eventos perdidos comprobando el estado antes de escribir.
4. Al cambiar de selección, cancelar lecturas prescindibles y descartar respuestas tardías. Al cerrar, soltar observadores, cachés y canales. Resolver primero el destino de las escrituras en curso.
5. Persistir la identidad global de GitKraft y las preferencias en el directorio de datos de la aplicación; recordar ubicaciones recientes por defecto, con opción para desactivar y borrar la lista. Mantener separados los datos de cada copia de trabajo. Evitar archivos auxiliares en el repositorio.

## Concurrencia

- Evitar E/S bloqueante en el hilo de la ventana. Usar comandos asíncronos, procesos con lectura incremental y trabajo bloqueante acotado para cálculos costosos. Una función `async` por sí sola no vuelve asíncrona una operación bloqueante.
- Dar prioridad a la selección visible. Unificar solicitudes idénticas y limitar las lecturas simultáneas globales.
- Empezar con una cola de mutaciones por directorio Git común, compartida entre ventanas y worktrees. Mantener el estado de cada índice por separado. No retener un bloqueo durante la interacción con el usuario.
- Otras aplicaciones pueden modificar el repositorio. La cola interna no sustituye los bloqueos de Git ni sus comprobaciones de concurrencia. Ante cambios externos, reconciliar el estado y volver a validar.
