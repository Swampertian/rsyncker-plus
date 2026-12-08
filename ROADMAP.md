# Roadmap

Fila de tarefas do agente autônomo. Fonte de leitura humana: TDD em
https://claude.ai/artifact/LJ1SdUnEf2vsQUupoDg8vp (seção 12).

Formato de cada item: `- [ ] \`slug\` — descrição. Aceite: critério.`

- `[ ]` pendente; `[x]` feito (marcado pelo agente no próprio commit da tarefa).
- Um item com branch `feat/<slug>` existente está aguardando revisão ou
  bloqueado: o agente pula para o próximo.
- O agente pega o primeiro item pendente, de cima para baixo.
- Testes: apenas unitários. Funções puras com entradas montadas no teste; sem
  processos externos, rede, containers ou binários falsos no PATH.

## Marco 1: formulário e remoto

- [ ] `lock-onchange-remote` — Travar "Ao alterar" quando a origem for remota (lacuna 1). Aceite: teste prova que job remoto com on-change é rejeitado na TUI e na CLI com mensagem clara.
- [ ] `key-field-validation` — Dica e validação do campo Chave/senha (lacuna 2). Aceite: teste prova que path inexistente é rejeitado e que texto que não parece path recebe aviso.
- [ ] `skip-unreachable` — Origem remota inacessível vira "pulado", não erro (lacuna 12). Aceite: teste prova que host inacessível gera status "pulado".
- [ ] `test-connection` — Testar conexão antes de salvar (lacuna 3). Aceite: comando `test-connection <job>` na CLI e ação no formulário; testes unitários da interpretação da saída e do código de saída do ssh; falha de autenticação sugere `ssh-copy-id`.
- [ ] `remote-browser` — Navegar pastas do remoto na TUI em vez de digitar o caminho. Aceite: após escolher o aparelho na descoberta, lista a raiz (módulos no daemon, home no SSH) via `rsync --list-only`; mostra só pastas, ordenadas; Enter entra, Backspace volta, tecla de seleção preenche origem ou destino; busca preguiçosa por nível com cache em memória; roda em background com timeout e sem prompt de senha; erro de autenticação usa `remote::explain`; testes unitários do parser da saída do `--list-only` e do estado de navegação.

## Marco 2: robustez

- [ ] `rsync-version-check` — Checar `rsync --version` no início (lacuna 11). Aceite: teste prova que versão < 3.1 e openrsync geram erro legível.
- [ ] `systemd-compat` — Garantir que as units geradas são válidas. Aceite: teste unitário confere que as units geradas para job local, remoto e watch só usam diretivas de uma lista suportada; versão mínima do systemd documentada a partir dessa lista.
- [ ] `systemd-compat-matrix` — Testar units em várias versões do systemd. Aceite: ferramenta manual (não é teste) em `script/` que, via podman, roda `systemd-analyze verify` nas units geradas em Debian 11, Ubuntu 22.04, Ubuntu 24.04 e Fedora atual; fora do `check.sh`; resultado por distro impresso em tabela.
- [ ] `linger-check` — Detectar linger desativado (lacuna 10). Aceite: teste prova que saída de `loginctl` sem linger gera aviso com o comando de ativação.
- [ ] `empty-mountpoint` — Detectar ponto de montagem vazio. Aceite: teste unitário da decisão: mesmo dispositivo que o diretório pai aborta o run.
- [ ] `doctor` — Comando `doctor`. Aceite: reúne versão do rsync, versão do systemd, linger, limite do inotify e ssh; saída humana e `--json`; teste por checagem.
- [ ] `uninstall` — Comando `uninstall` (lacuna 8). Aceite: teste unitário da lista de arquivos a remover: units e estado sempre; config só com flag explícita.
- [ ] `logs-screen` — Tela de logs. Aceite: tecla `l` mostra `journalctl --user` do job selecionado; teste da montagem do comando e do filtro.

## Marco 3: repo público

- [ ] `license` — Licença GPL-3.0. Aceite: arquivo `LICENSE` com o texto oficial e `license = "GPL-3.0-or-later"` no `Cargo.toml`.
- [ ] `readme` — README com instalação, uso, remoto e desinstalação. Aceite: todo comando citado existe na CLI atual.
- [ ] `release-config` — Config do cargo-dist e CHANGELOG. Aceite: config gerada e build local passando; nada é publicado.

## Marco 4: desktop

- [ ] `tray-icon` — Ícone na bandeja (StatusNotifierItem, crate `ksni`). Aceite: subcomando `tray` mostra estado dos jobs (ok, falha, rodando), ações "rodar agora" e "abrir TUI"; atualiza ao mudar o estado; arquivo de autostart instalável; teste do modelo de menu sem D-Bus. Validação visual fica com o dono.

## Marco 5: celular

- [ ] `phone-preset` — Preset "Celular (Termux)" no formulário. Aceite: escolher o preset preenche origem `ssh://`, porta 8022, caminho `/storage/emulated/0/DCIM` e modo cópia; teste do preenchimento na TUI e flag equivalente na CLI.
- [ ] `on-connect-trigger` — Gatilho "ao conectar" para origem remota. Aceite: detecção por sondagem periódica via timer do systemd (conexão TCP na porta do ssh, intervalo configurável, padrão 5 min); o job roda quando o host passa de inacessível para acessível e no máximo uma vez por janela de cooldown; teste da transição de estado com sonda falsa.

## Fora da execução autônoma

Testes ponta a ponta (lacuna 9, adiado), migração de nome, passphrase via
ssh-agent, macOS, descoberta via Tailscale, snapshot com `--link-dest`, notificações, restauração, backend cron.
