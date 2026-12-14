<script lang="ts">
    import Button from '@/components/ui/Button.svelte';
    import {
        fetchRegistrations,
        needsRegistering,
        register,
        registrationLabel,
        type Registrations,
    } from '@/lib/agentRegistration';
    import { onMount } from 'svelte';

    interface Props {
        labelClass: string;
    }

    let { labelClass }: Props = $props();

    let registrations = $state<Registrations | null>(null);
    let error = $state<string | null>(null);
    let isRegistering = $state(false);

    const agents = $derived(
        registrations
            ? [
                  { name: 'Claude Code', registration: registrations.claude },
                  { name: 'pi', registration: registrations.pi },
              ]
            : [],
    );
    const tones = { ok: 'bg-success', warn: 'bg-warning', off: 'bg-muted-foreground/40' };

    onMount(() => {
        fetchRegistrations()
            .then((answer) => (registrations = answer))
            .catch((failure: Error) => (error = failure.message));
    });

    async function registerAgents() {
        isRegistering = true;
        error = null;
        try {
            registrations = await register();
        } catch (failure) {
            error = (failure as Error).message;
        } finally {
            isRegistering = false;
        }
    }
</script>

<h4 class={labelClass}>MCP server</h4>
<p class="text-[11.5px] leading-snug text-muted-foreground">
    A claude this app starts has its tools already. Register them with Claude Code and pi so a claude typed into a
    shell, and pi, have them too. The old app's <span class="font-mono">tri-code</span> entry stays as it is.
</p>

<div class="mt-3 divide-y divide-border rounded-md border border-border">
    {#each agents as agent (agent.name)}
        {@const status = registrationLabel(agent.registration)}
        <div class="flex items-center gap-2.5 px-3 py-2 text-xs">
            <span class="text-foreground">{agent.name}</span>
            <span class="ml-auto flex items-center gap-1.5 text-muted-foreground">
                <span class="size-1.75 rounded-full {tones[status.tone]}"></span>
                {status.label}
            </span>
        </div>
    {:else}
        <div class="px-3 py-2 text-xs text-muted-foreground">{error ? 'Not read' : 'Reading…'}</div>
    {/each}
</div>

{#if error}
    <p class="mt-2 text-xs text-destructive">{error}</p>
{/if}

<div class="mt-3 flex items-center gap-2.5">
    <Button
        variant="primary"
        disabled={isRegistering || !registrations || !needsRegistering(registrations)}
        onclick={registerAgents}
    >
        {isRegistering ? 'Registering…' : 'Register'}
    </Button>
    <span class="font-mono text-[11px] text-muted-foreground">tri-code-next</span>
</div>
