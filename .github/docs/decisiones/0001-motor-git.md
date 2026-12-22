# 0001 · Motor de Git

[Registro de decisiones](README.md) · [Integración con Git](../arquitectura/git.md)

**Estado** — Aceptada el 22 de diciembre de 2026 para [H0](../producto/hitos.md).

## Problema

GitKraft necesita representar fielmente el estado de Git y ejecutar operaciones habituales con bajo consumo. La compatibilidad con flujos existentes, el trabajo en repositorios grandes y el coste de instalación importan tanto como la latencia de una consulta aislada.

## Alternativas

| Alternativa | Ventaja esperada | Coste o incertidumbre |
| --- | --- | --- |
| Ejecutable de Git del sistema desde Rust | Facilita aprovechar los mecanismos de configuración, credenciales, firma y hooks del usuario | Requiere localizar una versión compatible, crear procesos e interpretar su salida |
| Biblioteca nativa, por ejemplo libgit2 mediante git2 o gitoxide | Acceso en proceso y posibilidad de reutilizar estructuras en consultas frecuentes | Hay que validar cobertura de operaciones, compatibilidad de configuración, tamaño y mantenimiento |
| Motor híbrido | Permite especializar una consulta si se demuestra un cuello de botella | Añade dos implementaciones que deben coincidir en semántica e invalidación |

## Decisión

Empezar con un adaptador Rust para el ejecutable de Git instalado. Definir operaciones de dominio como consultar estado, obtener historial y preparar rutas. Mantener los argumentos y la interpretación de bytes dentro del adaptador. Exponer los mismos contratos a Vue si el motor cambia.

La hipótesis es que limitar las invocaciones, agrupar consultas y cargar por demanda será suficiente para el uso habitual. El coste de crear procesos y el acceso a Git desde el lanzador gráfico son riesgos específicos de esta elección.

## Validación y reconsideración

- En H0, el [adaptador Rust](../../../src-tauri/src/git.rs) detectó Git 2.47.1 al abrir el paquete en macOS. Se probaron también ausencia y salida inválida. El diagnóstico solo confirma la versión. Establecer un mínimo funcional al verificar consultas en H1.
- Para evitar buscar en el directorio actual, se usan ubicaciones de instalación conocidas. En macOS se revisan en orden `/opt/homebrew/bin/git`, `/usr/local/bin/git` y `/usr/bin/git`. En Linux se revisan `/usr/bin/git`, `/usr/local/bin/git` y `/bin/git`. En Windows se busca `Git/cmd/git.exe` en Program Files y en Programs bajo LocalAppData. Se prueba el primer archivo encontrado. Una instalación en otra ruta podría aparecer como ausente.
- La consulta se ejecuta desde la carpeta del binario. Tokio permite limitar la espera a cinco segundos, acotar la salida a 256 bytes y terminar el proceso si la tarea se cancela. No hay consultas periódicas.
- En H1, medir por separado arranque del proceso, lectura, análisis y transporte en los [escenarios de referencia](../ingenieria/rendimiento.md).
- Antes de adoptar otro motor, comparar una consulta problemática con iguales entradas, plataforma y resultados esperados. Comprobar estados parciales, worktrees, renombres, conflictos y nombres no triviales.
- Reabrir la decisión si la instalación resulta inviable, falta una garantía de seguridad o el coste del motor sigue dominando después de eliminar consultas redundantes.
