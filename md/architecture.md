# Architecture

## UI Layout

The interface uses a split-screen design:

- **Top 2/3**: Scrollable message history
  - Displays both user messages and agent responses
  - Messages stream in as they arrive from the agent
  
- **Bottom 1/3**: Multi-line input area
  - `Enter` inserts a newline
  - `Shift-Enter` or `Cmd-Enter` sends the message
  - Allows composing longer prompts comfortably

## Technology Stack

- **Rust** - For easy distribution and performance
- **ratatui** - Modern terminal UI framework (fork of tui-rs)
- **ACP Client** - Standalone implementation of the Agent Client Protocol

## Key Design Decisions

### Concurrent Input
The input area remains active while agent responses stream in. This allows:
- Preparing follow-up questions while reading responses
- Natural conversational flow
- Better user experience than blocking on agent responses

### Message Flow
1. User types in bottom pane
2. User sends with Shift/Cmd-Enter
3. Message appears in top pane immediately
4. Agent response streams into top pane as it arrives
5. Input area remains available throughout

## Future Considerations

As the project evolves, we'll need to address:
- Connection management and configuration
- Error display and status information
- Message history persistence
- Multi-session support
- Agent capability discovery

These will be tackled as needs become clear.
