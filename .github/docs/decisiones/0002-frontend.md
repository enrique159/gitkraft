# 0002 · Base del frontend

[Registro de decisiones](README.md) · [Convenciones](../ingenieria/convenciones.md)

**Estado** — Aceptada el 22 de diciembre de 2026 para [H0](../producto/hitos.md).

## Problema

Vue es un requisito. La interfaz combinará listas largas, selección cambiante, operaciones asíncronas y comparaciones de archivos. Se necesita una forma de detectar discrepancias entre los datos de Rust y las vistas sin cargar trabajo innecesario en la WebView.

## Decisión y alternativas

- Adoptar Vue 3 con componentes de archivo único, Composition API, TypeScript estricto y Vite. El tipado permite revisar modelos y respuestas antes de ejecutar la aplicación. Mantener validación en tiempo de ejecución en la frontera nativa.
- Empezar con composables por función y estado de sesión explícito. Considerar un almacén compartido como Pinia si varias pantallas necesitan coordinar el mismo estado y aparecen duplicaciones difíciles de mantener.
- Usar variables CSS y controles accesibles compartidos para los paneles. Evaluar componentes especializados para virtualización o diff antes de construirlos desde cero. Medir su coste con los mismos datos.
- JavaScript sin tipos reduciría la configuración inicial, pero dejaría más discrepancias de contratos para las pruebas de ejecución. Un conjunto completo de componentes podría acelerar algunas pantallas y aumentar el coste de personalización. Revisar ambas decisiones si los prototipos lo justifican.

## Evidencia para aceptar

En H0 se compiló la bienvenida y se comprobó la versión de Git mediante IPC real. Rust y Vue comparten [muestras de éxito y error](../../../src/shared/ipc/fixtures.json). Una prueba de Vue rechaza una versión numérica en lugar de una cadena. Ver [mediciones iniciales](../ingenieria/rendimiento.md). En H1, revisar el perfil de actualización del historial y comprobar que seleccionar una fila no obliga a renderizar toda la colección.
