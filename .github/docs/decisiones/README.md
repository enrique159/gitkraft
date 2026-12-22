# Registro de decisiones técnicas

[Guía principal](../../agents-instructions.md) · [Arquitectura](../arquitectura/estructura.md)

Este registro conserva el motivo de las decisiones que afectan al proyecto a largo plazo. Los requisitos dados por el promotor se distinguen de las opciones propuestas por el equipo.

| Tema | Estado | Seguimiento |
| --- | --- | --- |
| Aplicación de escritorio con Tauri 2, Rust y Vue | Requisito | [Guía principal](../../agents-instructions.md) |
| [0001 · Motor de Git](0001-motor-git.md) | Aceptada | Diagnóstico de H0 verificado. Medir consultas en H1 |
| [0002 · Base del frontend](0002-frontend.md) | Aceptada | Vue 3, TypeScript y Vite verificados en H0 |

## Cuándo registrar una decisión

Crear un registro si la elección altera requisitos de instalación, compatibilidad, seguridad, coste sostenido, persistencia o un contrato compartido. Las decisiones locales y fácilmente reversibles se pueden explicar en la revisión del cambio.

Usar un archivo numerado por decisión. Incluir estado, problema, restricciones, alternativas, elección, consecuencias y evidencia necesaria. Añadir fecha y referencia al cambio cuando se acepte. Una decisión puede pasar de propuesta a aceptada o descartada. Si una aceptada cambia, mantener la justificación histórica y enlazar su sucesora con el estado «Sustituida».

## Preguntas abiertas por etapa

- **Tras H0.** ¿Qué plataformas se incluirán en integración continua además del entorno macOS arm64 ya probado localmente?
- **H1.** ¿Qué coste tiene observar el sistema de archivos en repositorios grandes? ¿Qué límites de memoria y de respuesta se sostienen en cada equipo de referencia?
- **H2 y H3.** ¿Qué combinaciones de firma, credenciales y asistentes interactivos puede manejar el paquete instalado?
- **Distribución.** ¿Qué licencia, identificador de aplicación, formatos, sistemas mínimos y mecanismo de entrega se adoptarán?

Cerrar cada pregunta en la guía correspondiente o mediante una nueva decisión cuando haya evidencia.
