# Compatibilidade com o systemd

Versão mínima: **systemd 212**, rodando como instância de usuário
(`systemctl --user`).

O mínimo vem da diretiva mais nova que as units geradas usam:

| Diretiva | Unit | Desde |
|---|---|---|
| `Persistent=` | timer | 212 |
| `OnCalendar=` (`hourly`, `daily`, `weekly`) | timer | 197 |
| `Unit=` | timer | 197 |
| `RequiresMountsFor=` | service (drop-in) | anterior a 197 |
| `Type=oneshot`, `Nice=`, `IOSchedulingClass=` | service | anterior a 197 |
| `Restart=on-failure`, `RestartSec=` | watch | anterior a 197 |

Toda distribuição com suporte atual passa bem desse mínimo
(Debian 11 tem o 247; Ubuntu 22.04, o 249).

## Como as units são checadas

- `cargo test --test systemd_verify` gera as units de um job local, um remoto
  e um com "ao alterar" num diretório temporário e roda
  `systemd-analyze --user verify` nelas. Sem `systemd-analyze`, o teste
  avisa e passa.
- `script/systemd-matrix.sh` repete a checagem em várias distros via podman.
