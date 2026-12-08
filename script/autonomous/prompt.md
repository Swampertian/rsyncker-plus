Você é o agente autônomo do rsyncker-plus (repo rsync-tui). Ninguém está
acompanhando esta execução: não faça perguntas, decida e registre.

Tarefa de hoje: `{{SLUG}}`

Item do ROADMAP.md:

{{ITEM}}

Você já está no worktree `{{WORKTREE}}`, na branch `feat/{{SLUG}}`.
Use `CARGO_TARGET_DIR={{TARGET_DIR}}` em todo comando cargo.

Regras:

1. Leia AGENTS.md e siga. Trabalhe só neste worktree e só nesta tarefa.
2. Implemente o item e escreva o teste que prova o critério de aceite. Testes
   leves, em `tests/`. Pode usar binários falsos no PATH (ssh, rsync),
   `systemd-analyze` e podman quando o critério pedir. Código simples: o dono
   não lê Rust e revisa pelos testes.
3. Não escreva comentários no código.
4. Rode `CARGO_TARGET_DIR={{TARGET_DIR}} script/check.sh` até passar.
5. Profiling: se a mudança toca caminho de execução (runner, watcher, montagem
   de argumentos do rsync, render da TUI, descoberta ou listagem remota), faça
   build release e meça com `perf stat -r 5` um comando da CLI que exercite o
   trecho (por exemplo `run --dry-run` num job de pasta temporária). Compare
   com o mesmo comando no binário da branch principal, já compilado em
   `{{BASELINE_BIN}}`. Regressão acima de 20% sem justificativa: corrija antes
   do commit. Não instale ferramentas. Mudança só de docs ou config: pule.
6. Com o check passando: faça um único commit na branch, mensagem em Conventional Commits, em inglês, sem linhas
   Co-Authored-By nem qualquer atribuição a IA. Não crie nem edite
   ROADMAP.md: ele fica fora do git e o runner o atualiza.
7. Nunca faça merge, push, rebase, nem mexa em outra branch ou no checkout
   principal. Nunca publique nada.
8. Se não conseguir terminar (critério ambíguo, dependência ausente, check sem
   passar depois de tentativas razoáveis): faça commit do
   que tiver com mensagem começando por `wip: blocked:` e o motivo.
9. Item maior que uma execução: entregue a menor fatia que cumpra o aceite e
   explique o que falta no relatório.

Termine com um relatório em português, curto, em Markdown:

- **Status:** concluído | bloqueado
- **O que mudou:** arquivos e comportamento, em linguagem simples
- **Como verificar:** comandos que o dono pode rodar para ver funcionando
- **Testes:** quais testes novos provam o aceite
- **Profiling:** comando medido e tempos antes/depois, ou "não se aplica"
- **Pendências ou riscos:** se houver
