# ai-usage-smooth

Os limites das suas assinaturas de IA na barra do [Smooth](https://github.com/fursonek/smooth), o shell para Windows 11: um anel por conta e, ao clicar, cada
limite com o reinício e o ritmo. Funciona com Claude, Codex, Copilot, SuperGrok, Antigravity, Cursor, OpenRouter e tudo o que o
[ai-usagebar](https://github.com/akitaonrails/ai-usagebar) lê.

[English](README.md) (versão completa)

O Smooth já tem uma ilha de limites de IA, que aceita arquivos no formato dele. Este programa consulta o ai-usagebar e mantém esse arquivo atualizado. O Smooth não é
modificado e continua recebendo atualizações.

## Instalar

Requer Windows 11 e Smooth 0.7 ou mais novo, aberto ao menos uma vez.

1. Baixe o zip da [última versão](https://github.com/JacksonVasconcelos/ai-usage-smooth/releases/latest) e extraia. Os programas não são assinados; confira o hash em `SHA256SUMS.txt`.
2. Na pasta extraída:

   ```powershell
   .\ai-usage-smooth.exe install --replace-native
   ```

3. Se a ilha não aparecer, ative-a nas configurações do Smooth, na página de ilhas.

`--replace-native` desliga a leitura própria do Smooth (T3 Code, Claude e Codex), para as contas não aparecerem duas vezes.

Os serviços e as chaves de API são definidos no [`config.toml` do ai-usagebar](https://github.com/akitaonrails/ai-usagebar/blob/main/docs/configuration.md).

Para usar um servidor [ai-usage-web](https://github.com/JacksonVasconcelos/ai-usage-web):

```powershell
.\ai-usage-smooth.exe install --replace-native --url http://servidor:8790 --token-file C:\caminho\token.txt
```

## Remover

```powershell
& "$env:LOCALAPPDATA\Programs\ai-usage-smooth\ai-usage-smooth.exe" uninstall
```

Desfaz tudo; só fica uma cópia da configuração antiga do Smooth. Troque `uninstall` por `status` para ver o que está conectado.

## O que não cabe

O formato do Smooth não aceita gráfico de tendência, texto de erro, créditos de reset nem botão de atualizar. Uma conta com falha mantém os últimos números por até uma
semana, e o Smooth mostra a idade deles.

## Licença

[MIT](LICENSE). Projeto independente do Smooth, do ai-usagebar e dos serviços de IA citados.
