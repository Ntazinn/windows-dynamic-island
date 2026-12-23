# Ilha NTA

Fork de trabalho da Dynamic Island for Windows (GPL-3.0-or-later).

- Base atual: 0.8.0-beta.1 (branch `ilha-nta/mvp`), nao mais a v0.7.0.
- Build portatil no Windows via GitHub Actions: `.github/workflows/build-ilha-nta.yml`
  (push em branch `ilha-nta/**` ou workflow_dispatch), artefato zip portatil.
- Nenhum dado pessoal neste repositorio: contas e cidade sao configuracao
  local de cada pessoa, vazias por padrao. A aba de jogo e do plugin local,
  sem conta embutida; o clima usa cidade configuravel local.

## Mudancas deste fork

- Navegacao dupla: abas continuam e setas laterais passam para o modulo
  vizinho em todos os modulos, inclusive nativos e de plugin.
- Aparencia editavel em Configuracoes > Aparencia: sliders de opacidade
  (`appearance.opacity`, 40-100) e tamanho da ilha aberta
  (`appearance.scale`, 70-120), salvos em `settings.json`; preset de borda roxo.
- Rede do monitor do sistema sempre em MB/s por padrao
  (`monitor.networkMb`, ligado; desligar volta a escalar B/s, KB/s, MB/s, GB/s).
  O ajuste fica nas configuracoes do modulo Monitor do sistema.
- Temperaturas no monitor do sistema quando ha sensor acessivel sem
  driver/admin: GPU via NVML do driver NVIDIA ja instalado; CPU pela zona
  termica ACPI que o Windows expoe (muitos desktops nao tem, e o sensor
  interno da CPU exige driver/admin, entao pode ficar sem numero).
- Brilho real via DDC/CI: modulo nativo Brilho com um slider por monitor
  fisico (principal primeiro); monitor que recusar DDC/CI fica desativado.
  Os valores reais tambem vao para `Documentos\IlhaNta\brightness-state.json`
  (`{"main": 80, "side": 60}`) para o painel do plugin mostrar.
- Modo jogo (Configuracoes > Comportamento, ligado por padrao): esconde a
  ilha enquanto um jogo da lista editavel de executaveis esta em tela cheia
  no monitor dela e traz de volta quando fecha/sai da tela cheia. Padrao:
  `VALORANT-Win64-Shipping.exe`. Vale mesmo com o ocultar generico desligado.
- Notify mirando modulo: `POST /notify` (e `/activity`) da API local aceita
  o campo opcional `module` com o id da aba a abrir ao expandir — id nativo
  (ex.: `"monitor"`, `"music"`) ou de plugin (`"plugin:<plugin>:<modulo>"`).
  Sem `module`, o comportamento e o de sempre (so o aviso). Id desconhecido
  ou modulo desligado e ignorado. Ver `docs/local-api/README.md`.
- Aviso de pedido de permissao (so aviso, nunca aprova): o app le
  `Documentos\IlhaNta\permission-alert.json` a cada segundo e mostra um alerta
  com atencao. Formato:

  ```json
  {
    "active": true,
    "id": "2026-12-22-1330-1",
    "title": "Permissao pedida",
    "subtitle": "O que esta sendo pedido. Aprove no cartao oficial.",
    "caption": "13:30",
    "seconds": 120
  }
  ```

  `id` novo mostra de novo; reescrever o mesmo conteudo nao repete.
  `{"active": false}` ou apagar o arquivo limpa o aviso. `seconds` e opcional
  (padrao 120, entre 10 e 3600); `title`, `subtitle` e `caption` tambem.
  O alerta nao tem botao nem acao e nada e escrito de volta no arquivo:
  aprovar continua sendo no cartao oficial de permissao.

- Canal de comando do agente (controle em segundo plano, sem mouse/painel):
  escrever `Documentos\IlhaNta\island-command.json` com um `id` novo a cada
  comando (reescrever o mesmo id/conteudo nao reaplica). Campos opcionais:
  `brightness` (`{"main":50,"side":50}`, DDC/CI), `opacity` (40-100),
  `scale` (70-120), `module` (id da aba a abrir), `gameMode`, `hidden`,
  `pinned`, `collapse`, `autostart`, `notify`
  (`title`/`subtitle`/`caption`/`seconds`/`module`), `permissionAlert`
  (so aviso, nunca aprova), `media` (`action`: `play`/`pause`/`toggle`/
  `next`/`previous` pela sessao de midia do Windows; `volume` 0-100 e
  `muted`, com `volumeTarget` `system` ou `app`) e `settings` (mapa
  generico de qualquer chave de ajuste da ilha). Alias so de brilho:
  `brightness-command.json` com `{"main":50,"side":50}`. A ilha escreve
  `Documentos\IlhaNta\island-state.json` com os valores atuais (brilho,
  opacidade, tamanho, modo jogo, modulos ligados, sessao de midia/volume)
  e o resultado do ultimo comando, para conferir sem presumir. Comando
  antigo ja presente na abertura do app nao dispara de novo.
- Abas sempre visiveis com a ilha aberta: a barra inferior mostra todos os
  modulos ligados em qualquer modulo (antes so fixados/ocupados/o aberto
  apareciam, e os outros sumiam dependendo do modulo), inclusive no peek,
  e o conteudo do modulo e recortado na area dele sem cobrir as abas.
- Notificacao comum x permissao: permissao aguardando e ambar/laranja, com
  icone de cadeado, selo "PERMISSÃO AGUARDANDO" e borda brilhante; a
  notificacao comum fica no roxo padrao com sino. Da para diferenciar de
  olhar, sem ler.
