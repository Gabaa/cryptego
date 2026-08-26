use std::marker::PhantomData;

use async_trait::async_trait;
use cryptego_core::{
    commit::CommitmentScheme,
    transport::{
        Message, Transport, TransportConnectError, TransportConnector, TransportListener,
        TransportRecvError, TransportSendError,
    },
};
use futures::SinkExt;
use iroh::{
    Endpoint, EndpointAddr,
    endpoint::{Builder, Connection, RecvStream, SendStream, presets},
};
use iroh_tickets::endpoint::EndpointTicket;
use tokio_stream::StreamExt;
use tokio_util::{
    bytes::{Buf, BufMut, Bytes},
    codec::{FramedRead, FramedWrite, LengthDelimitedCodec},
};
use tracing::error;

/*
addr: EndpointAddr,
) -> anyhow::Result<WorkerState> {
    let ep = Endpoint::bind(presets::N0).await?;
    let conn = ep.connect(addr, b"cryptego").await?;
    match conn.open_uni().await {
        Ok(send_stream) => {
            // Notify main thread that we have connected to a peer.
            let stream_id = send_stream.id();
            tx_event.send(Event::ConnectedToPeer(stream_id)).await?;

            // TODO: remove this
            send_stream
                .write_all(b"msg")
                .await
                .context("unable to write all")?;

*/

pub struct IrohTransportListener<CS: CommitmentScheme> {
    endpoint: Endpoint,
    phantom: PhantomData<CS>,
}

#[async_trait]
impl<CS: CommitmentScheme> TransportListener<CS> for IrohTransportListener<CS> {
    type Output = IrohTransport<CS>;
    type TransportListenerConfig = ();

    async fn listen(_config: ()) -> Result<Self, TransportConnectError> {
        let endpoint = Builder::new(presets::N0)
            .alpns(vec![b"cryptego".to_vec()])
            .bind()
            .await
            .unwrap();

        Ok(IrohTransportListener {
            endpoint,
            phantom: PhantomData,
        })
    }

    async fn accept(self) -> Result<Self::Output, TransportConnectError> {
        match self.endpoint.accept().await {
            Some(incoming) => match incoming.await {
                Ok(conn) => {
                    let (ss, mut rs) = match conn.accept_bi().await {
                        Ok(v) => v,
                        Err(err) => {
                            todo!("{}", err)
                        }
                    };
                    // TODO: send a message instead of arbitrary data?
                    let mut buf = [0; 3];
                    rs.read_exact(&mut buf).await.unwrap();
                    Ok(IrohTransport::new(self.endpoint, conn, ss, rs).await)
                }
                Err(err) => todo!("Error while accepting connection: {err}"),
            },
            None => todo!("Endpoint closed while accepting connection"),
        }
    }

    fn listen_addr(&self) -> String {
        EndpointTicket::new(self.endpoint.addr()).to_string()
    }
}

#[derive(Debug)]
pub struct IrohTransportConnector<CS: CommitmentScheme> {
    addr: EndpointAddr,
    phantom: PhantomData<CS>,
}

impl<CS: CommitmentScheme> IrohTransportConnector<CS> {
    pub fn new(ticket: EndpointTicket) -> anyhow::Result<IrohTransportConnector<CS>> {
        Ok(IrohTransportConnector {
            addr: ticket.endpoint_addr().clone(),
            phantom: PhantomData,
        })
    }
}

#[async_trait]
impl<CS: CommitmentScheme> TransportConnector<CS> for IrohTransportConnector<CS> {
    type Output = IrohTransport<CS>;

    async fn connect(self) -> Result<Self::Output, TransportConnectError> {
        let endpoint = match Endpoint::bind(presets::N0).await {
            Ok(endpoint) => endpoint,
            Err(err) => {
                // TODO
                todo!("{}", err)
            }
        };
        let conn = match endpoint.connect(self.addr, b"cryptego").await {
            Ok(conn) => conn,
            Err(err) => {
                todo!("{}", err)
            }
        };
        match conn.open_bi().await {
            Ok((mut ss, rs)) => {
                // TODO!!!
                ss.write_all(b"msg").await.unwrap();

                Ok(IrohTransport::new(endpoint, conn, ss, rs).await)
            }
            Err(err) => {
                todo!("{err}")
            }
        }
    }
}

#[derive(Debug)]
pub struct IrohTransport<CS> {
    #[expect(dead_code)]
    endpoint: Endpoint,
    conn: Connection,
    reader: FramedRead<RecvStream, LengthDelimitedCodec>,
    writer: FramedWrite<SendStream, LengthDelimitedCodec>,
    phantom: PhantomData<CS>,
}

impl<CS: CommitmentScheme> IrohTransport<CS> {
    pub async fn new(endpoint: Endpoint, conn: Connection, ss: SendStream, rs: RecvStream) -> Self {
        let reader = LengthDelimitedCodec::builder().new_read(rs);
        let writer = LengthDelimitedCodec::builder().new_write(ss);

        IrohTransport {
            endpoint,
            conn,
            reader,
            writer,
            phantom: PhantomData,
        }
    }
}

#[async_trait]
impl<CS: CommitmentScheme> Transport<CS> for IrohTransport<CS> {
    async fn recv(&mut self) -> Result<Message<CS>, TransportRecvError> {
        match self.reader.next().await {
            Some(Ok(bytes)) => {
                let message = ciborium::from_reader(bytes.reader());
                message.map_err(|err| TransportRecvError::DeserializeFailed(Box::new(err)))
            }
            Some(Err(err)) => Err(TransportRecvError::ReceiveFailed(Box::new(err))),
            None => Err(TransportRecvError::PeerDisconnected),
        }
    }

    async fn send(&mut self, message: Message<CS>) -> Result<(), TransportSendError> {
        let mut bytes = Vec::new();
        ciborium::into_writer(&message, (&mut bytes).writer()).map_err(|err| {
            error!("Failed ({err}) to serialize message: {message:?}");
            TransportSendError::SerializeFailed(Box::new(err))
        })?;

        self.writer
            .send(Bytes::from(bytes))
            .await
            .map_err(|err| TransportSendError::FailedToSend(Box::new(err)))
    }

    fn peer_addr(&self) -> String {
        self.conn.remote_id().to_string()
    }
}
