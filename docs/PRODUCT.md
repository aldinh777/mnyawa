# Mnyala Wallet product goals

[Home](../README.md) · [Portfolio targets](CHAINS.md) · [Wallet flows](FLOWS.md) · [Device sync](SYNC.md)

## Why I’m building Mnyala

I want one place to track my own crypto portfolio. Every mobile wallet I tried was missing at least one or two of the networks I use. That left me switching between apps to answer three everyday questions.

- How much of each coin do I own, and where do I hold it?
- What is each holding worth right now, and what is my whole portfolio worth?
- How much have I gained or lost on each coin and overall?

I also use several devices. I want to set up my portfolio once, carry my data and preferences across devices, and keep using each device independently.

## One portfolio across networks

The [31 network and coin pairs](CHAINS.md) reflect the holdings that motivated this project. Coverage drives development priorities. A watch-only account should be enough to start tracking holdings wherever the network supports it. Signing support can follow independently.

The portfolio should show a balance and market value for each holding, with a breakdown by account and network. For example, I should be able to see where I hold ETH across five networks and how much those holdings contribute to my portfolio. Count each holding once.

## Real-time value and profit or loss

Use live market prices to value the latest known balances. Show when balances and prices were updated separately. A fresh price can change the displayed value while the saved coin balance stays the same.

Show profit or loss per coin and for the portfolio. Current balances and prices alone cannot tell me what I paid. When acquisition costs are missing, identify the gap and explain which holdings are included in any partial result. Keep manual transaction import under my control.

## My data on my devices

Mnyala is decentralized in the sense that each device stores its own data and works without a central wallet account or server. The terminal stores wallet organization and watched addresses locally and fetches live balances and prices. Offline review remains a goal for Android, desktop and browser.

I want to pair my own devices and sync the full set of portable portfolio records and preferences I choose, including watch addresses, asset selections, labels, history, acquisition costs and display settings. The [sharing policy](SYNC.md) keeps signing keys, credentials and local trust decisions on each device.

The browser and interactive terminal refresh on open, wallet switch and manual refresh. Both show 24-hour market movement at current quantities. Continuous updates and cost-basis profit or loss are still planned.

## Open decisions

- Which market data sources, display currencies and update intervals should live pricing support?
- How should I enter or import acquisition costs for holdings I already own?
- How should profit and loss account for fees, partial sales and transfers between my own accounts? How should realized and unrealized results be presented?
